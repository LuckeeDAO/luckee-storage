//! Storage 标准接口定义
//! 
//! 定义了存储系统的标准接口，包括IPFS集成、元数据管理、备份等。

use cosmwasm_schema::{cw_serde, QueryResponses};
use cosmwasm_std::{Addr, Uint128, Timestamp, Binary, Decimal};

/// 存储类型
#[cw_serde]
pub enum StorageType {
    /// IPFS存储
    IPFS,
    /// 链上存储
    OnChain,
    /// 混合存储
    Hybrid,
}

/// 文件信息
#[cw_serde]
pub struct FileInfo {
    pub file_id: String,
    pub name: String,
    pub size: u64,
    pub content_type: String,
    pub hash: String,
    pub storage_type: StorageType,
    pub ipfs_cid: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub owner: String,
    pub public: bool,
}

/// 元数据信息
#[cw_serde]
pub struct MetadataInfo {
    pub metadata_id: String,
    pub name: String,
    pub description: String,
    pub attributes: Vec<MetadataAttribute>,
    pub file_id: Option<String>,
    pub ipfs_cid: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub owner: String,
    pub schema_version: String,
}

/// 元数据属性
#[cw_serde]
pub struct MetadataAttribute {
    pub key: String,
    pub value: String,
    pub value_type: MetadataValueType,
}

/// 元数据值类型
#[cw_serde]
pub enum MetadataValueType {
    /// 字符串
    String,
    /// 数字
    Number,
    /// 布尔值
    Boolean,
    /// 日期
    Date,
    /// 数组
    Array,
    /// 对象
    Object,
}

/// 备份信息
#[cw_serde]
pub struct BackupInfo {
    pub backup_id: String,
    pub name: String,
    pub description: String,
    pub file_ids: Vec<String>,
    pub created_at: Timestamp,
    pub size: u64,
    pub status: BackupStatus,
    pub retention_days: u32,
    pub auto_backup: bool,
}

/// 备份状态
#[cw_serde]
pub enum BackupStatus {
    /// 进行中
    InProgress,
    /// 已完成
    Completed,
    /// 失败
    Failed,
    /// 已过期
    Expired,
}

/// IPFS节点信息
#[cw_serde]
pub struct IPFSNode {
    pub node_id: String,
    pub address: String,
    pub port: u16,
    pub protocol: String,
    pub active: bool,
    pub last_ping: Option<Timestamp>,
    pub success_rate: Decimal,
}

/// 存储统计
#[cw_serde]
pub struct StorageStats {
    pub total_files: u64,
    pub total_size: u64,
    pub ipfs_files: u64,
    pub onchain_files: u64,
    pub total_metadata: u64,
    pub total_backups: u64,
    pub active_backups: u64,
    pub storage_usage: Decimal,
}

/// 存储执行消息
#[cw_serde]
pub enum StorageExecuteMsg {
    /// 上传文件
    UploadFile {
        name: String,
        content: Binary,
        content_type: String,
        storage_type: StorageType,
        public: bool,
    },
    /// 下载文件
    DownloadFile {
        file_id: String,
    },
    /// 删除文件
    DeleteFile {
        file_id: String,
    },
    /// 创建元数据
    CreateMetadata {
        name: String,
        description: String,
        attributes: Vec<MetadataAttribute>,
        file_id: Option<String>,
        schema_version: String,
    },
    /// 更新元数据
    UpdateMetadata {
        metadata_id: String,
        name: Option<String>,
        description: Option<String>,
        attributes: Option<Vec<MetadataAttribute>>,
    },
    /// 删除元数据
    DeleteMetadata {
        metadata_id: String,
    },
    /// 创建备份
    CreateBackup {
        name: String,
        description: String,
        file_ids: Vec<String>,
        retention_days: u32,
        auto_backup: bool,
    },
    /// 恢复备份
    RestoreBackup {
        backup_id: String,
    },
    /// 删除备份
    DeleteBackup {
        backup_id: String,
    },
    /// 添加IPFS节点
    AddIPFSNode {
        address: String,
        port: u16,
        protocol: String,
    },
    /// 移除IPFS节点
    RemoveIPFSNode {
        node_id: String,
    },
    /// 同步到IPFS
    SyncToIPFS {
        file_id: String,
    },
    /// 从IPFS同步
    SyncFromIPFS {
        ipfs_cid: String,
        name: String,
    },
}

/// 存储查询消息
#[cw_serde]
#[derive(QueryResponses)]
pub enum StorageQueryMsg {
    /// 获取文件信息
    #[returns(FileInfo)]
    GetFileInfo { file_id: String },
    
    /// 获取所有文件
    #[returns(Vec<FileInfo>)]
    GetAllFiles { 
        start_after: Option<String>, 
        limit: Option<u32> 
    },
    
    /// 获取用户文件
    #[returns(Vec<FileInfo>)]
    GetUserFiles { 
        owner: String,
        start_after: Option<String>, 
        limit: Option<u32> 
    },
    
    /// 获取元数据信息
    #[returns(MetadataInfo)]
    GetMetadataInfo { metadata_id: String },
    
    /// 获取所有元数据
    #[returns(Vec<MetadataInfo>)]
    GetAllMetadata { 
        start_after: Option<String>, 
        limit: Option<u32> 
    },
    
    /// 获取备份信息
    #[returns(BackupInfo)]
    GetBackupInfo { backup_id: String },
    
    /// 获取所有备份
    #[returns(Vec<BackupInfo>)]
    GetAllBackups {},
    
    /// 获取IPFS节点
    #[returns(IPFSNode)]
    GetIPFSNode { node_id: String },
    
    /// 获取所有IPFS节点
    #[returns(Vec<IPFSNode>)]
    GetAllIPFSNodes {},
    
    /// 获取存储统计
    #[returns(StorageStats)]
    GetStorageStats {},
    
    /// 搜索文件
    #[returns(Vec<FileInfo>)]
    SearchFiles { 
        query: String,
        content_type: Option<String>,
        storage_type: Option<StorageType>,
    },
}

/// 存储事件
#[cw_serde]
pub struct StorageEvent {
    pub event_id: String,
    pub event_type: StorageEventType,
    pub file_id: Option<String>,
    pub metadata_id: Option<String>,
    pub backup_id: Option<String>,
    pub actor: String,
    pub timestamp: Timestamp,
    pub details: String,
}

/// 存储事件类型
#[cw_serde]
pub enum StorageEventType {
    /// 文件上传
    FileUploaded,
    /// 文件下载
    FileDownloaded,
    /// 文件删除
    FileDeleted,
    /// 元数据创建
    MetadataCreated,
    /// 元数据更新
    MetadataUpdated,
    /// 元数据删除
    MetadataDeleted,
    /// 备份创建
    BackupCreated,
    /// 备份恢复
    BackupRestored,
    /// 备份删除
    BackupDeleted,
    /// IPFS同步
    IPFSSynced,
}

/// 存储错误类型
#[cw_serde]
pub enum StorageError {
    /// 文件不存在
    FileNotFound,
    /// 元数据不存在
    MetadataNotFound,
    /// 备份不存在
    BackupNotFound,
    /// IPFS节点不存在
    IPFSNodeNotFound,
    /// 文件过大
    FileTooLarge,
    /// 存储空间不足
    InsufficientStorage,
    /// IPFS连接失败
    IPFSConnectionFailed,
    /// 备份失败
    BackupFailed,
    /// 恢复失败
    RestoreFailed,
    /// 权限不足
    Unauthorized,
    /// 参数无效
    InvalidParameter,
    /// 文件格式不支持
    UnsupportedFileFormat,
    /// 存储类型不支持
    UnsupportedStorageType,
    /// 合约暂停
    ContractPaused,
    /// 未知错误
    Unknown,
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::FileNotFound => write!(f, "File not found"),
            StorageError::MetadataNotFound => write!(f, "Metadata not found"),
            StorageError::BackupNotFound => write!(f, "Backup not found"),
            StorageError::IPFSNodeNotFound => write!(f, "IPFS node not found"),
            StorageError::FileTooLarge => write!(f, "File too large"),
            StorageError::InsufficientStorage => write!(f, "Insufficient storage"),
            StorageError::IPFSConnectionFailed => write!(f, "IPFS connection failed"),
            StorageError::BackupFailed => write!(f, "Backup failed"),
            StorageError::RestoreFailed => write!(f, "Restore failed"),
            StorageError::Unauthorized => write!(f, "Unauthorized"),
            StorageError::InvalidParameter => write!(f, "Invalid parameter"),
            StorageError::UnsupportedFileFormat => write!(f, "Unsupported file format"),
            StorageError::UnsupportedStorageType => write!(f, "Unsupported storage type"),
            StorageError::ContractPaused => write!(f, "Contract paused"),
            StorageError::Unknown => write!(f, "Unknown error"),
        }
    }
}

impl std::error::Error for StorageError {}
