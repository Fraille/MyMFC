# CPU and GPU concurrency

## Windows decision

Implemented as a development preview. CPU-only and GPU-only modes remain available. Hybrid runs one CPU group plus one or more selected GPUs. Physical multi-GPU acceptance is pending.

## Evidence from the pinned build

- The [Windows build script](https://github.com/TheHmmka/MFCMiner/blob/2664720518e30502e306f61866bb30e31b96a2fa/Scripts/build-windows.ps1#L26-L28) selects different node and CUDA source revisions. The [reference launcher](https://github.com/TheHmmka/MFCMiner/blob/2664720518e30502e306f61866bb30e31b96a2fa/Sources/Session/miner_session.py#L365) sets CPU threads to zero in GPU mode. This is launcher behavior.
- The [node service](https://github.com/PavelMuntyan/mfcoin-2/blob/fe62999030d7a2316e1bbd1b63d524fa2955ba4e/node/src/service.rs#L278-L344) makes its worker available to RPC and creates CPU threads separately. The [node RPC](https://github.com/PavelMuntyan/mfcoin-2/blob/fe62999030d7a2316e1bbd1b63d524fa2955ba4e/node/src/pow.rs#L225-L277) checks the current parent on submission. The interface reviewed here does not reserve work per client. Concurrent requests may become stale. A successful local block belongs to the node session unless independent evidence identifies a device.
- The [CPU patch](https://github.com/TheHmmka/MFCMiner/blob/2664720518e30502e306f61866bb30e31b96a2fa/ThirdParty/mfcoin-2.patch#L100-L150) reads a thread count. The [Windows CUDA patch](https://github.com/TheHmmka/MFCMiner/blob/2664720518e30502e306f61866bb30e31b96a2fa/ThirdParty/mfcoin-cuda-windows.patch#L230-L282) reads a percentage. A shared control file could request all available CPU threads or pause CUDA unexpectedly.
- The [CUDA client](https://github.com/PavelMuntyan/mfcoin-2/blob/3375c2fe488b58ddf182bae7a3a461c165049d88/mining/cuda-sha256.cu#L397-L412) selects one device per process. Its [online path](https://github.com/PavelMuntyan/mfcoin-2/blob/3375c2fe488b58ddf182bae7a3a461c165049d88/mining/cuda-sha256.cu#L280-L319) requests work and submits results over RPC. Multiple independent clients are a candidate design. Neither unique work allocation nor additive throughput is established.

## Implementation

The supervisor uses a single node, per-worker gates, job-wide cleanup and one CUDA process per selected UUID. A process exit pauses the whole group before recovery. Recovery checks the same selected cards again. Device identity, rate filtering and storage are described in [Architecture](ARCHITECTURE.md). CPU temperature and total machine power are not measured. Per-device efficiency includes GPU power only.

## Acceptance before wider use

- Offline tests with simulated children and clocks must cover gate separation, duplicate UUID rejection, missing devices, stale data, independent process exits, concurrent samples, single block accounting, stop during backoff and cleanup of all children.
- With explicit authorization, compare CPU only, GPU only and combined runs using the same node state and load settings. Record measured rates, stale submissions, temperatures, resource contention and total system power if available. Reject an apparent speedup based only on adding standalone measurements.
- Two physical cards are required to validate binding, mixed limits, cooling, driver errors and safe shutdown of all workers. Test sensor loss using fixtures. Do not intentionally overheat hardware.

## Apple Silicon Hybrid preview

The [pinned ARM64 node service](https://github.com/PavelMuntyan/mfcoin-2/blob/e46c69103086f73fcb1441906a3e1ed4dd6e7fe7/node/src/service.rs#L235-L336) exposes local PoW RPC independently of the CPU thread count. The [CPU patch](https://github.com/TheHmmka/MFCMiner/blob/973746b69951a299cad9d644ebc0c25571e730da/ThirdParty/mfcoin-2.patch) reads the thread count from its own gate. The [Metal worker](https://github.com/TheHmmka/MFCMiner/blob/973746b69951a299cad9d644ebc0c25571e730da/Sources/Metal/MetalMiner.swift#L284-L375) receives a separate load gate and uses a random starting nonce for new work. There is no coordinated reservation of nonce ranges. Combined reported hashrate does not establish unique work or improved throughput.

Smart Mining adjusts only the Metal gate. The shared supervisor pauses both gates on sync loss. A GPU thermal fault ends the session, including CPU work. Compare CPU, Metal and Hybrid on the same Mac only with separate authorization for each test. Avoid extrapolating sensor compatibility or sustained performance to other Apple Silicon models.
