# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,490 | 0.8292× | 0.82× | ✅ |
| timer | 206,317 | 274,526 | 0.7515× | 0.75185× | ✅ |
| app | 130,206 | 139,562 | 0.9330× | 0.92× | ✅ |
| http2 | 19,298 | 21,457 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,360 | 0.9891× | 0.98× | ✅ |
| mysql | 50,856 | 51,609 | 0.9854× | 0.97× | ✅ |
| http-client | 34,748 | 37,445 | 0.9280× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,819 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,059 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,806 | 0.9528× | 0.94295× | ✅ |
| http2-concurrent | 363,453 | 426,768 | 0.8516× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,785 | 0.6602× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,390 | 26,651 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,306 | 87,706 | 0.9612× | 0.96× | ✅ |
| dns | 231,440 | 233,867 | 0.9896× | 0.99× | ✅ |
| file | 103,850 | 129,441 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
