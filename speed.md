# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `302893e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,038 | 15,792 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,098 | 18,754 | 0.9117× | 0.91× | ✅ |
| json | 22,282 | 23,633 | 0.9428× | 0.95× | ✅ |
| service-health | 16,640 | 18,351 | 0.9067× | 0.91× | ✅ |
| websocket | 7,005 | 8,509 | 0.8232× | 0.82× | ✅ |
| timer | 206,098 | 327,515 | 0.6293× | 0.63× | ✅ |
| app | 130,508 | 141,225 | 0.9241× | 0.92× | ✅ |
| http2 | 19,969 | 21,347 | 0.9355× | 0.92× | ✅ |
| table | 222,584 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,190 | 101,618 | 0.9072× | 0.9× | ✅ |
| task | 33,059 | 33,524 | 0.9861× | 0.98× | ✅ |
| mysql | 50,851 | 52,292 | 0.9725× | 0.97× | ✅ |
| http-client | 35,592 | 37,712 | 0.9438× | 0.93× | ✅ |
| gzip | 194,507 | 197,661 | 0.9840× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,880 | 109,370 | 0.9772× | 0.98× | ✅ |
| wss | 102,116 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,150 | 51,703 | 0.9893× | 0.98× | ✅ |
| process-mode | 16,035 | 17,832 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 359,307 | 422,113 | 0.8512× | 0.85× | ✅ |
| websocket-64k | 84,929 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,339 | 17,416 | 0.6511× | 0.65× | ✅ |
| upload | 417,566 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,302 | 64,836 | 0.5136× | 0.52× | ✅ |
| client | 19,043 | 20,468 | 0.9304× | 0.93× | ✅ |
| socket | 20,249 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,323 | 25,412 | 0.9178× | 0.92× | ✅ |
| sqlite | 23,886 | 25,916 | 0.9217× | 0.92× | ✅ |
| curl | 84,481 | 87,875 | 0.9614× | 0.96× | ✅ |
| dns | 231,434 | 235,186 | 0.9840× | 0.99× | ✅ |
| file | 104,317 | 134,337 | 0.7765× | 0.79× | ✅ |

Geometric mean 0.8385×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
