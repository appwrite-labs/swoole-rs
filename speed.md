# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `84dabc3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| connect | 18,576 | 20,593 | 0.9021× | 0.89× | ✅ |
| https | 106,751 | 109,373 | 0.9760× | 0.98× | ✅ |
| wss | 102,110 | 105,240 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,901 | 17,815 | 0.8926× | 0.89× | ✅ |
| http2-concurrent | 359,653 | 422,112 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,929 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,416 | 0.6510× | 0.65× | ✅ |
| upload | 417,427 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,767 | 0.5131× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,782 | 0.9236× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,744 | 25,912 | 0.9163× | 0.92× | ✅ |
| curl | 84,093 | 87,875 | 0.9570× | 0.96× | ✅ |
| dns | 231,063 | 235,024 | 0.9831× | 0.99× | ✅ |
| file | 104,167 | 134,342 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.7935×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
