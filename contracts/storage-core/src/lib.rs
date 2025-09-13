//! 存储核心合约
//! 
//! 负责存储系统的核心功能，包括文件管理、元数据管理、备份等。

use cosmwasm_std::{
    entry_point, to_binary, Binary, Deps, DepsMut, Env, MessageInfo, Response, StdResult,
    Addr, Uint128, Timestamp, WasmMsg, CosmosMsg
};
use cosmwasm_schema::{cw_serde, QueryResponses};
use cw_storage_plus::{Map, Item};
use sha2::{Sha256, Digest};
use storage_interface::{
    FileInfo, MetadataInfo, MetadataAttribute, MetadataValueType, BackupInfo, BackupStatus,
    IPFSNode, StorageStats, StorageType, StorageExecuteMsg, StorageQueryMsg, StorageError
};

// 版本信息
const CONTRACT_NAME: &str = "crates.io:storage-core";
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

// 存储结构
const FILES: Map<String, FileInfo> = Map::new("files");
const METADATA: Map<String, MetadataInfo> = Map::new("metadata");
const BACKUPS: Map<String, BackupInfo> = Map::new("backups");
const IPFS_NODES: Map<String, IPFSNode> = Map::new("ipfs_nodes");
const STORAGE_CONFIG: Item<StorageConfig> = Item::new("storage_config");
const STORAGE_STATS: Item<StorageStats> = Item::new("storage_stats");
const NEXT_FILE_ID: Item<u64> = Item::new("next_file_id");
const NEXT_METADATA_ID: Item<u64> = Item::new("next_metadata_id");
const NEXT_BACKUP_ID: Item<u64> = Item::new("next_backup_id");

#[cw_serde]
pub struct StorageConfig {
    pub admin: String,
    pub max_file_size: u64,
    pub max_total_storage: u64,
    pub allowed_content_types: Vec<String>,
    pub ipfs_gateway: String,
    pub backup_retention_days: u32,
    pub auto_backup_enabled: bool,
}

#[cw_serde]
pub struct InstantiateMsg {
    pub admin: String,
    pub max_file_size: Option<u64>,
    pub max_total_storage: Option<u64>,
    pub ipfs_gateway: Option<String>,
    pub backup_retention_days: Option<u32>,
}

#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    msg: InstantiateMsg,
) -> StdResult<Response> {
    let config = StorageConfig {
        admin: msg.admin,
        max_file_size: msg.max_file_size.unwrap_or(10 * 1024 * 1024), // 10MB
        max_total_storage: msg.max_total_storage.unwrap_or(100 * 1024 * 1024), // 100MB
        allowed_content_types: vec![
            "text/plain".to_string(),
            "application/json".to_string(),
            "image/jpeg".to_string(),
            "image/png".to_string(),
            "application/pdf".to_string(),
        ],
        ipfs_gateway: msg.ipfs_gateway.unwrap_or_else(|| "https://ipfs.io/ipfs/".to_string()),
        backup_retention_days: msg.backup_retention_days.unwrap_or(30),
        auto_backup_enabled: true,
    };
    
    let stats = StorageStats {
        total_files: 0,
        total_size: 0,
        ipfs_files: 0,
        onchain_files: 0,
        total_metadata: 0,
        total_backups: 0,
        active_backups: 0,
        storage_usage: Decimal::zero(),
    };
    
    STORAGE_CONFIG.save(deps.storage, &config)?;
    STORAGE_STATS.save(deps.storage, &stats)?;
    NEXT_FILE_ID.save(deps.storage, &1u64)?;
    NEXT_METADATA_ID.save(deps.storage, &1u64)?;
    NEXT_BACKUP_ID.save(deps.storage, &1u64)?;
    
    Ok(Response::new()
        .add_attribute("method", "instantiate")
        .add_attribute("admin", config.admin))
}

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: StorageExecuteMsg,
) -> StdResult<Response> {
    match msg {
        StorageExecuteMsg::UploadFile {
            name,
            content,
            content_type,
            storage_type,
            public,
        } => {
            execute_upload_file(deps, env, info, name, content, content_type, storage_type, public)
        }
        StorageExecuteMsg::DownloadFile { file_id } => {
            execute_download_file(deps, env, info, file_id)
        }
        StorageExecuteMsg::DeleteFile { file_id } => {
            execute_delete_file(deps, env, info, file_id)
        }
        StorageExecuteMsg::CreateMetadata {
            name,
            description,
            attributes,
            file_id,
            schema_version,
        } => {
            execute_create_metadata(deps, env, info, name, description, attributes, file_id, schema_version)
        }
        StorageExecuteMsg::UpdateMetadata {
            metadata_id,
            name,
            description,
            attributes,
        } => {
            execute_update_metadata(deps, env, info, metadata_id, name, description, attributes)
        }
        StorageExecuteMsg::DeleteMetadata { metadata_id } => {
            execute_delete_metadata(deps, env, info, metadata_id)
        }
        StorageExecuteMsg::CreateBackup {
            name,
            description,
            file_ids,
            retention_days,
            auto_backup,
        } => {
            execute_create_backup(deps, env, info, name, description, file_ids, retention_days, auto_backup)
        }
        StorageExecuteMsg::RestoreBackup { backup_id } => {
            execute_restore_backup(deps, env, info, backup_id)
        }
        StorageExecuteMsg::DeleteBackup { backup_id } => {
            execute_delete_backup(deps, env, info, backup_id)
        }
        StorageExecuteMsg::AddIPFSNode { address, port, protocol } => {
            execute_add_ipfs_node(deps, env, info, address, port, protocol)
        }
        StorageExecuteMsg::RemoveIPFSNode { node_id } => {
            execute_remove_ipfs_node(deps, env, info, node_id)
        }
        StorageExecuteMsg::SyncToIPFS { file_id } => {
            execute_sync_to_ipfs(deps, env, info, file_id)
        }
        StorageExecuteMsg::SyncFromIPFS { ipfs_cid, name } => {
            execute_sync_from_ipfs(deps, env, info, ipfs_cid, name)
        }
    }
}

#[entry_point]
pub fn query(deps: Deps, _env: Env, msg: StorageQueryMsg) -> StdResult<Binary> {
    match msg {
        StorageQueryMsg::GetFileInfo { file_id } => {
            to_binary(&query_file_info(deps, file_id)?)
        }
        StorageQueryMsg::GetAllFiles { start_after, limit } => {
            to_binary(&query_all_files(deps, start_after, limit)?)
        }
        StorageQueryMsg::GetUserFiles { owner, start_after, limit } => {
            to_binary(&query_user_files(deps, owner, start_after, limit)?)
        }
        StorageQueryMsg::GetMetadataInfo { metadata_id } => {
            to_binary(&query_metadata_info(deps, metadata_id)?)
        }
        StorageQueryMsg::GetAllMetadata { start_after, limit } => {
            to_binary(&query_all_metadata(deps, start_after, limit)?)
        }
        StorageQueryMsg::GetBackupInfo { backup_id } => {
            to_binary(&query_backup_info(deps, backup_id)?)
        }
        StorageQueryMsg::GetAllBackups {} => {
            to_binary(&query_all_backups(deps)?)
        }
        StorageQueryMsg::GetIPFSNode { node_id } => {
            to_binary(&query_ipfs_node(deps, node_id)?)
        }
        StorageQueryMsg::GetAllIPFSNodes {} => {
            to_binary(&query_all_ipfs_nodes(deps)?)
        }
        StorageQueryMsg::GetStorageStats {} => {
            to_binary(&query_storage_stats(deps)?)
        }
        StorageQueryMsg::SearchFiles { query, content_type, storage_type } => {
            to_binary(&query_search_files(deps, query, content_type, storage_type)?)
        }
    }
}

// 执行函数实现
fn execute_upload_file(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    content: Binary,
    content_type: String,
    storage_type: StorageType,
    public: bool,
) -> StdResult<Response> {
    let config = STORAGE_CONFIG.load(deps.storage)?;
    
    // 检查文件大小
    if content.len() as u64 > config.max_file_size {
        return Err(StorageError::FileTooLarge.into());
    }
    
    // 检查内容类型
    if !config.allowed_content_types.contains(&content_type) {
        return Err(StorageError::UnsupportedFileFormat.into());
    }
    
    // 检查总存储空间
    let stats = STORAGE_STATS.load(deps.storage)?;
    if stats.total_size + content.len() as u64 > config.max_total_storage {
        return Err(StorageError::InsufficientStorage.into());
    }
    
    // 生成文件ID
    let file_id = NEXT_FILE_ID.load(deps.storage)?;
    NEXT_FILE_ID.save(deps.storage, &(file_id + 1))?;
    
    // 计算文件哈希
    let hash = calculate_file_hash(&content);
    
    // 创建文件信息
    let file_info = FileInfo {
        file_id: file_id.to_string(),
        name: name.clone(),
        size: content.len() as u64,
        content_type: content_type.clone(),
        hash: hash.clone(),
        storage_type: storage_type.clone(),
        ipfs_cid: None,
        created_at: env.block.time,
        updated_at: env.block.time,
        owner: info.sender.to_string(),
        public,
    };
    
    // 保存文件信息
    FILES.save(deps.storage, &file_id.to_string(), &file_info)?;
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_files += 1;
        stats.total_size += content.len() as u64;
        match storage_type {
            StorageType::IPFS => stats.ipfs_files += 1,
            StorageType::OnChain => stats.onchain_files += 1,
            StorageType::Hybrid => stats.onchain_files += 1,
        }
        stats.storage_usage = Decimal::from_ratio(stats.total_size, config.max_total_storage);
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "upload_file")
        .add_attribute("file_id", file_id.to_string())
        .add_attribute("name", name)
        .add_attribute("size", content.len().to_string())
        .add_attribute("hash", hash))
}

fn execute_download_file(
    deps: Deps,
    _env: Env,
    info: MessageInfo,
    file_id: String,
) -> StdResult<Response> {
    // 获取文件信息
    let file_info = FILES.load(deps.storage, &file_id)
        .map_err(|_| StorageError::FileNotFound.into())?;
    
    // 检查权限
    if !file_info.public && file_info.owner != info.sender.to_string() {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 这里应该返回文件内容，但CosmWasm不支持直接返回大文件
    // 实际实现中应该通过其他方式提供文件下载
    
    Ok(Response::new()
        .add_attribute("method", "download_file")
        .add_attribute("file_id", file_id)
        .add_attribute("name", file_info.name)
        .add_attribute("size", file_info.size.to_string()))
}

fn execute_delete_file(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    file_id: String,
) -> StdResult<Response> {
    // 获取文件信息
    let file_info = FILES.load(deps.storage, &file_id)
        .map_err(|_| StorageError::FileNotFound.into())?;
    
    // 检查权限
    if file_info.owner != info.sender.to_string() {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 删除文件
    FILES.remove(deps.storage, &file_id);
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_files = stats.total_files.saturating_sub(1);
        stats.total_size = stats.total_size.saturating_sub(file_info.size);
        match file_info.storage_type {
            StorageType::IPFS => stats.ipfs_files = stats.ipfs_files.saturating_sub(1),
            StorageType::OnChain => stats.onchain_files = stats.onchain_files.saturating_sub(1),
            StorageType::Hybrid => stats.onchain_files = stats.onchain_files.saturating_sub(1),
        }
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "delete_file")
        .add_attribute("file_id", file_id))
}

fn execute_create_metadata(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    description: String,
    attributes: Vec<MetadataAttribute>,
    file_id: Option<String>,
    schema_version: String,
) -> StdResult<Response> {
    // 验证文件ID
    if let Some(fid) = &file_id {
        if !FILES.has(deps.storage, fid) {
            return Err(StorageError::FileNotFound.into());
        }
    }
    
    // 生成元数据ID
    let metadata_id = NEXT_METADATA_ID.load(deps.storage)?;
    NEXT_METADATA_ID.save(deps.storage, &(metadata_id + 1))?;
    
    // 创建元数据信息
    let metadata_info = MetadataInfo {
        metadata_id: metadata_id.to_string(),
        name: name.clone(),
        description: description.clone(),
        attributes: attributes.clone(),
        file_id: file_id.clone(),
        ipfs_cid: None,
        created_at: env.block.time,
        updated_at: env.block.time,
        owner: info.sender.to_string(),
        schema_version,
    };
    
    // 保存元数据信息
    METADATA.save(deps.storage, &metadata_id.to_string(), &metadata_info)?;
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_metadata += 1;
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "create_metadata")
        .add_attribute("metadata_id", metadata_id.to_string())
        .add_attribute("name", name))
}

fn execute_update_metadata(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    metadata_id: String,
    name: Option<String>,
    description: Option<String>,
    attributes: Option<Vec<MetadataAttribute>>,
) -> StdResult<Response> {
    // 获取元数据信息
    let mut metadata_info = METADATA.load(deps.storage, &metadata_id)
        .map_err(|_| StorageError::MetadataNotFound.into())?;
    
    // 检查权限
    if metadata_info.owner != info.sender.to_string() {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 更新元数据
    if let Some(new_name) = name {
        metadata_info.name = new_name;
    }
    if let Some(new_description) = description {
        metadata_info.description = new_description;
    }
    if let Some(new_attributes) = attributes {
        metadata_info.attributes = new_attributes;
    }
    metadata_info.updated_at = env.block.time;
    
    // 保存元数据信息
    METADATA.save(deps.storage, &metadata_id, &metadata_info)?;
    
    Ok(Response::new()
        .add_attribute("method", "update_metadata")
        .add_attribute("metadata_id", metadata_id))
}

fn execute_delete_metadata(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    metadata_id: String,
) -> StdResult<Response> {
    // 获取元数据信息
    let metadata_info = METADATA.load(deps.storage, &metadata_id)
        .map_err(|_| StorageError::MetadataNotFound.into())?;
    
    // 检查权限
    if metadata_info.owner != info.sender.to_string() {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 删除元数据
    METADATA.remove(deps.storage, &metadata_id);
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_metadata = stats.total_metadata.saturating_sub(1);
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "delete_metadata")
        .add_attribute("metadata_id", metadata_id))
}

fn execute_create_backup(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    description: String,
    file_ids: Vec<String>,
    retention_days: u32,
    auto_backup: bool,
) -> StdResult<Response> {
    // 验证文件ID
    for file_id in &file_ids {
        if !FILES.has(deps.storage, file_id) {
            return Err(StorageError::FileNotFound.into());
        }
    }
    
    // 生成备份ID
    let backup_id = NEXT_BACKUP_ID.load(deps.storage)?;
    NEXT_BACKUP_ID.save(deps.storage, &(backup_id + 1))?;
    
    // 计算备份大小
    let mut total_size = 0u64;
    for file_id in &file_ids {
        if let Ok(file_info) = FILES.load(deps.storage, file_id) {
            total_size += file_info.size;
        }
    }
    
    // 创建备份信息
    let backup_info = BackupInfo {
        backup_id: backup_id.to_string(),
        name: name.clone(),
        description: description.clone(),
        file_ids: file_ids.clone(),
        created_at: env.block.time,
        size: total_size,
        status: BackupStatus::InProgress,
        retention_days,
        auto_backup,
    };
    
    // 保存备份信息
    BACKUPS.save(deps.storage, &backup_id.to_string(), &backup_info)?;
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_backups += 1;
        stats.active_backups += 1;
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "create_backup")
        .add_attribute("backup_id", backup_id.to_string())
        .add_attribute("name", name)
        .add_attribute("file_count", file_ids.len().to_string()))
}

fn execute_restore_backup(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    backup_id: String,
) -> StdResult<Response> {
    // 获取备份信息
    let backup_info = BACKUPS.load(deps.storage, &backup_id)
        .map_err(|_| StorageError::BackupNotFound.into())?;
    
    // 检查备份状态
    if !matches!(backup_info.status, BackupStatus::Completed) {
        return Err(StorageError::RestoreFailed.into());
    }
    
    // 这里应该实现备份恢复逻辑
    // 实际实现中需要恢复文件内容
    
    Ok(Response::new()
        .add_attribute("method", "restore_backup")
        .add_attribute("backup_id", backup_id)
        .add_attribute("file_count", backup_info.file_ids.len().to_string()))
}

fn execute_delete_backup(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    backup_id: String,
) -> StdResult<Response> {
    // 获取备份信息
    let backup_info = BACKUPS.load(deps.storage, &backup_id)
        .map_err(|_| StorageError::BackupNotFound.into())?;
    
    // 删除备份
    BACKUPS.remove(deps.storage, &backup_id);
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_backups = stats.total_backups.saturating_sub(1);
        stats.active_backups = stats.active_backups.saturating_sub(1);
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "delete_backup")
        .add_attribute("backup_id", backup_id))
}

fn execute_add_ipfs_node(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    address: String,
    port: u16,
    protocol: String,
) -> StdResult<Response> {
    // 检查权限（简化：只有管理员可以添加节点）
    let config = STORAGE_CONFIG.load(deps.storage)?;
    if info.sender.to_string() != config.admin {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 生成节点ID
    let node_id = format!("{}_{}", address, port);
    
    // 创建IPFS节点信息
    let ipfs_node = IPFSNode {
        node_id: node_id.clone(),
        address: address.clone(),
        port,
        protocol: protocol.clone(),
        active: true,
        last_ping: Some(env.block.time),
        success_rate: Decimal::from_ratio(1u128, 1u128),
    };
    
    // 保存IPFS节点信息
    IPFS_NODES.save(deps.storage, &node_id, &ipfs_node)?;
    
    Ok(Response::new()
        .add_attribute("method", "add_ipfs_node")
        .add_attribute("node_id", node_id)
        .add_attribute("address", address)
        .add_attribute("port", port.to_string()))
}

fn execute_remove_ipfs_node(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    node_id: String,
) -> StdResult<Response> {
    // 检查权限
    let config = STORAGE_CONFIG.load(deps.storage)?;
    if info.sender.to_string() != config.admin {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 检查节点是否存在
    if !IPFS_NODES.has(deps.storage, &node_id) {
        return Err(StorageError::IPFSNodeNotFound.into());
    }
    
    // 删除IPFS节点
    IPFS_NODES.remove(deps.storage, &node_id);
    
    Ok(Response::new()
        .add_attribute("method", "remove_ipfs_node")
        .add_attribute("node_id", node_id))
}

fn execute_sync_to_ipfs(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    file_id: String,
) -> StdResult<Response> {
    // 获取文件信息
    let mut file_info = FILES.load(deps.storage, &file_id)
        .map_err(|_| StorageError::FileNotFound.into())?;
    
    // 检查权限
    if file_info.owner != info.sender.to_string() {
        return Err(StorageError::Unauthorized.into());
    }
    
    // 这里应该实现IPFS同步逻辑
    // 实际实现中需要调用IPFS API上传文件
    
    // 模拟IPFS CID生成
    let ipfs_cid = format!("Qm{}", file_info.hash);
    file_info.ipfs_cid = Some(ipfs_cid.clone());
    file_info.updated_at = env.block.time;
    
    // 保存文件信息
    FILES.save(deps.storage, &file_id, &file_info)?;
    
    Ok(Response::new()
        .add_attribute("method", "sync_to_ipfs")
        .add_attribute("file_id", file_id)
        .add_attribute("ipfs_cid", ipfs_cid))
}

fn execute_sync_from_ipfs(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    ipfs_cid: String,
    name: String,
) -> StdResult<Response> {
    // 这里应该实现从IPFS同步文件的逻辑
    // 实际实现中需要调用IPFS API下载文件
    
    // 模拟文件信息
    let file_id = NEXT_FILE_ID.load(deps.storage)?;
    NEXT_FILE_ID.save(deps.storage, &(file_id + 1))?;
    
    let file_info = FileInfo {
        file_id: file_id.to_string(),
        name: name.clone(),
        size: 0, // 实际实现中应该获取真实文件大小
        content_type: "application/octet-stream".to_string(),
        hash: ipfs_cid.clone(),
        storage_type: StorageType::IPFS,
        ipfs_cid: Some(ipfs_cid.clone()),
        created_at: env.block.time,
        updated_at: env.block.time,
        owner: info.sender.to_string(),
        public: true,
    };
    
    // 保存文件信息
    FILES.save(deps.storage, &file_id.to_string(), &file_info)?;
    
    // 更新统计信息
    update_stats(deps.storage, |stats| {
        stats.total_files += 1;
        stats.ipfs_files += 1;
    })?;
    
    Ok(Response::new()
        .add_attribute("method", "sync_from_ipfs")
        .add_attribute("file_id", file_id.to_string())
        .add_attribute("ipfs_cid", ipfs_cid)
        .add_attribute("name", name))
}

// 查询函数实现
fn query_file_info(deps: Deps, file_id: String) -> StdResult<FileInfo> {
    FILES.load(deps.storage, &file_id)
        .map_err(|_| StorageError::FileNotFound.into())
}

fn query_all_files(
    deps: Deps,
    start_after: Option<String>,
    limit: Option<u32>,
) -> StdResult<Vec<FileInfo>> {
    let limit = limit.unwrap_or(30).min(30) as usize;
    let start = start_after.map(|s| cosmwasm_std::Bound::ExclusiveRaw(s.into()));
    
    let mut files = Vec::new();
    for result in FILES.range(deps.storage, start, None, cosmwasm_std::Order::Ascending)
        .take(limit)
    {
        let (_, file) = result?;
        files.push(file);
    }
    Ok(files)
}

fn query_user_files(
    deps: Deps,
    owner: String,
    start_after: Option<String>,
    limit: Option<u32>,
) -> StdResult<Vec<FileInfo>> {
    let limit = limit.unwrap_or(30).min(30) as usize;
    let start = start_after.map(|s| cosmwasm_std::Bound::ExclusiveRaw(s.into()));
    
    let mut files = Vec::new();
    for result in FILES.range(deps.storage, start, None, cosmwasm_std::Order::Ascending)
        .take(limit)
    {
        let (_, file) = result?;
        if file.owner == owner {
            files.push(file);
        }
    }
    Ok(files)
}

fn query_metadata_info(deps: Deps, metadata_id: String) -> StdResult<MetadataInfo> {
    METADATA.load(deps.storage, &metadata_id)
        .map_err(|_| StorageError::MetadataNotFound.into())
}

fn query_all_metadata(
    deps: Deps,
    start_after: Option<String>,
    limit: Option<u32>,
) -> StdResult<Vec<MetadataInfo>> {
    let limit = limit.unwrap_or(30).min(30) as usize;
    let start = start_after.map(|s| cosmwasm_std::Bound::ExclusiveRaw(s.into()));
    
    let mut metadata = Vec::new();
    for result in METADATA.range(deps.storage, start, None, cosmwasm_std::Order::Ascending)
        .take(limit)
    {
        let (_, meta) = result?;
        metadata.push(meta);
    }
    Ok(metadata)
}

fn query_backup_info(deps: Deps, backup_id: String) -> StdResult<BackupInfo> {
    BACKUPS.load(deps.storage, &backup_id)
        .map_err(|_| StorageError::BackupNotFound.into())
}

fn query_all_backups(deps: Deps) -> StdResult<Vec<BackupInfo>> {
    let mut backups = Vec::new();
    for result in BACKUPS.range(deps.storage, None, None, cosmwasm_std::Order::Ascending) {
        let (_, backup) = result?;
        backups.push(backup);
    }
    Ok(backups)
}

fn query_ipfs_node(deps: Deps, node_id: String) -> StdResult<IPFSNode> {
    IPFS_NODES.load(deps.storage, &node_id)
        .map_err(|_| StorageError::IPFSNodeNotFound.into())
}

fn query_all_ipfs_nodes(deps: Deps) -> StdResult<Vec<IPFSNode>> {
    let mut nodes = Vec::new();
    for result in IPFS_NODES.range(deps.storage, None, None, cosmwasm_std::Order::Ascending) {
        let (_, node) = result?;
        nodes.push(node);
    }
    Ok(nodes)
}

fn query_storage_stats(deps: Deps) -> StdResult<StorageStats> {
    STORAGE_STATS.load(deps.storage)
}

fn query_search_files(
    deps: Deps,
    query: String,
    content_type: Option<String>,
    storage_type: Option<StorageType>,
) -> StdResult<Vec<FileInfo>> {
    let mut files = Vec::new();
    
    for result in FILES.range(deps.storage, None, None, cosmwasm_std::Order::Ascending) {
        let (_, file) = result?;
        
        // 检查查询条件
        if !file.name.contains(&query) {
            continue;
        }
        
        if let Some(ct) = &content_type {
            if file.content_type != *ct {
                continue;
            }
        }
        
        if let Some(st) = &storage_type {
            if file.storage_type != *st {
                continue;
            }
        }
        
        files.push(file);
    }
    
    Ok(files)
}

// 辅助函数
fn calculate_file_hash(content: &Binary) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    let hash = hasher.finalize();
    format!("{:x}", hash)
}

fn update_stats<F>(storage: &mut dyn cosmwasm_std::Storage, update_fn: F) -> StdResult<()>
where
    F: FnOnce(&mut StorageStats),
{
    let mut stats = STORAGE_STATS.load(storage)?;
    update_fn(&mut stats);
    STORAGE_STATS.save(storage, &stats)
}

impl From<StorageError> for cosmwasm_std::StdError {
    fn from(err: StorageError) -> Self {
        cosmwasm_std::StdError::generic_err(err.to_string())
    }
}
