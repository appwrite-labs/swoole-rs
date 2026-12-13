# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,746 | 0.8863× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,581 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,039 | 8,487 | 0.8295× | 0.82× | ✅ |
| timer | 206,864 | 275,088 | 0.7520× | 0.75185× | ✅ |
| app | 130,166 | 139,558 | 0.9327× | 0.92× | ✅ |
| http2 | 19,298 | 21,462 | 0.8992× | 0.92× | ✅ |
| table | 222,521 | 245,935 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,869 | 51,618 | 0.9855× | 0.97× | ✅ |
| http-client | 34,737 | 37,446 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,790 | 0.9537× | 0.94295× | ✅ |
| http2-concurrent | 363,382 | 426,575 | 0.8519× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,781 | 0.6604× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,451 | 0.5164× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,223 | 21,496 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,383 | 26,655 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,777 | 25,857 | 0.9195× | 0.92× | ✅ |
| curl | 84,363 | 87,703 | 0.9619× | 0.96× | ✅ |
| dns | 231,138 | 233,679 | 0.9891× | 0.99× | ✅ |
| file | 103,845 | 129,438 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
