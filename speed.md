# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,486 | 0.8296× | 0.82× | ✅ |
| timer | 206,343 | 274,473 | 0.7518× | 0.75185× | ✅ |
| app | 130,194 | 139,514 | 0.9332× | 0.92× | ✅ |
| http2 | 19,296 | 21,457 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,857 | 51,606 | 0.9855× | 0.97× | ✅ |
| http-client | 34,749 | 37,443 | 0.9280× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,801 | 0.9534× | 0.94295× | ✅ |
| http2-concurrent | 362,848 | 426,768 | 0.8502× | 0.85× | ✅ |
| websocket-64k | 84,989 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,781 | 0.6603× | 0.67314× | ✅ |
| upload | 417,458 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,300 | 64,440 | 0.5168× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,498 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,383 | 26,642 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,781 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,366 | 87,774 | 0.9612× | 0.96× | ✅ |
| dns | 231,392 | 233,902 | 0.9893× | 0.99× | ✅ |
| file | 103,841 | 129,429 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
