# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,489 | 0.8293× | 0.82× | ✅ |
| timer | 206,295 | 274,517 | 0.7515× | 0.75185× | ✅ |
| app | 130,181 | 139,576 | 0.9327× | 0.92× | ✅ |
| http2 | 19,296 | 21,457 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,856 | 51,600 | 0.9856× | 0.97× | ✅ |
| http-client | 34,704 | 37,450 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,162 | 426,768 | 0.8510× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,458 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,380 | 64,520 | 0.5174× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,383 | 26,652 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,287 | 87,642 | 0.9617× | 0.96× | ✅ |
| dns | 230,981 | 234,083 | 0.9867× | 0.99× | ✅ |
| file | 103,835 | 129,437 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
