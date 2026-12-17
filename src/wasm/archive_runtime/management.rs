//! Measurements exposed to the standard management beans.

pub const COMMITTED_VIRTUAL_MEMORY: i32 = 0;
pub const TOTAL_SWAP: i32 = 1;
pub const FREE_SWAP: i32 = 2;
pub const PROCESS_CPU_TIME: i32 = 3;
pub const FREE_MEMORY: i32 = 4;
pub const TOTAL_MEMORY: i32 = 5;

pub const LOAD_AVERAGE: i32 = 0;
pub const SYSTEM_CPU_LOAD: i32 = 1;
pub const PROCESS_CPU_LOAD: i32 = 2;
pub const LOAD_AVERAGE_FIVE: i32 = 3;
pub const LOAD_AVERAGE_FIFTEEN: i32 = 4;

pub const GC_COLLECTION_COUNT: i32 = 0;
pub const GC_COLLECTION_TIME: i32 = 1;

pub const THREAD_CPU_SUPPORTED: i32 = 0;
pub const THREAD_CPU_ENABLED: i32 = 1;
pub const THREAD_CPU_SET_ENABLED: i32 = 2;
pub const THREAD_CPU_TOTAL: i32 = 3;
pub const THREAD_CPU_USER: i32 = 4;

pub const THREAD_CPU_RESUME: i32 = 0;
pub const THREAD_CPU_PAUSE: i32 = 1;
pub const THREAD_CPU_END: i32 = 2;

pub const CLASS_LOADING_ACTIVE: i32 = 0;
pub const CLASS_LOADING_TOTAL: i32 = 1;
pub const CLASS_LOADING_UNLOADED: i32 = 2;
pub const CLASS_LOADING_VERBOSE: i32 = 3;
pub const CLASS_LOADING_SET_VERBOSE: i32 = 4;

pub const MEMORY_HEAP: i32 = 0;
pub const MEMORY_NON_HEAP: i32 = 1;
pub const MEMORY_HEAP_PEAK: i32 = 2;
/// Returns a negative used value before the first completed collection.
pub const MEMORY_HEAP_COLLECTION: i32 = 3;
pub const MEMORY_PENDING_FINALIZATION: i32 = 0;
pub const MEMORY_VERBOSE: i32 = 1;
pub const MEMORY_SET_VERBOSE: i32 = 2;
pub const MEMORY_RESET_HEAP_PEAK: i32 = 3;

pub const RUNTIME_ARGUMENTS_ENV: &str = "JAVAWC_RUNTIME_INPUT_ARGUMENTS";
pub const RUNTIME_START_TIME: i32 = 0;
pub const RUNTIME_UPTIME: i32 = 1;
pub const RUNTIME_PID: i32 = 2;
pub const RUNTIME_COMPILATION_TIME: i32 = 3;

pub const MBEAN_SERVER_PARSE: i32 = 0;
pub const MBEAN_SERVER_UNION: i32 = 1;
pub const MBEAN_PARSE: i32 = 2;
pub const MBEAN_MATCH: i32 = 3;
pub const QUERY_MBEANS: i32 = 1 << 11;
pub const QUERY_NAMES: i32 = 1 << 12;
