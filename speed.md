# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,345 | 274,562 | 0.7515× | 0.75185× | ✅ |
| app | 130,165 | 139,482 | 0.9332× | 0.92× | ✅ |
| http2 | 19,299 | 21,457 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,849 | 51,615 | 0.9852× | 0.97× | ✅ |
| http-client | 34,739 | 37,450 | 0.9276× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,017 | 16,793 | 0.9538× | 0.94295× | ✅ |
| http2-concurrent | 362,943 | 426,576 | 0.8508× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6600× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,275 | 64,415 | 0.5166× | 0.52× | ✅ |
| client | 19,014 | 20,189 | 0.9418× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,382 | 26,641 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,777 | 25,848 | 0.9199× | 0.92× | ✅ |
| curl | 84,277 | 87,775 | 0.9602× | 0.96× | ✅ |
| dns | 231,734 | 233,898 | 0.9907× | 0.99× | ✅ |
| file | 103,835 | 129,428 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
