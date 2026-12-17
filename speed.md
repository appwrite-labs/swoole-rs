# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,610 | 0.9408× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,301 | 274,507 | 0.7515× | 0.75185× | ✅ |
| app | 130,199 | 139,532 | 0.9331× | 0.92× | ✅ |
| http2 | 19,294 | 21,458 | 0.8992× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,857 | 51,618 | 0.9852× | 0.97× | ✅ |
| http-client | 34,741 | 37,446 | 0.9278× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,164 | 0.9477× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,824 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,018 | 16,806 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 362,925 | 426,772 | 0.8504× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6599× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,016 | 20,186 | 0.9421× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,383 | 26,637 | 0.8778× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,188 | 87,638 | 0.9606× | 0.96× | ✅ |
| dns | 231,155 | 233,749 | 0.9889× | 0.99× | ✅ |
| file | 103,841 | 129,428 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
