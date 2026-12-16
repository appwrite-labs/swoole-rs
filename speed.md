# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,610 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,039 | 8,487 | 0.8295× | 0.82× | ✅ |
| timer | 206,266 | 274,767 | 0.7507× | 0.75185× | ✅ |
| app | 130,174 | 139,547 | 0.9328× | 0.92× | ✅ |
| http2 | 19,301 | 21,456 | 0.8995× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,355 | 0.9893× | 0.98× | ✅ |
| mysql | 50,858 | 51,606 | 0.9855× | 0.97× | ✅ |
| http-client | 34,752 | 37,450 | 0.9280× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,049 | 0.9725× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,018 | 16,804 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 362,716 | 426,768 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6600× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,393 | 0.3312× | 0.34× | ✅ |
| static | 33,286 | 64,422 | 0.5167× | 0.52× | ✅ |
| client | 19,019 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,385 | 26,652 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,785 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,312 | 87,780 | 0.9605× | 0.96× | ✅ |
| dns | 231,320 | 234,044 | 0.9884× | 0.99× | ✅ |
| file | 103,844 | 129,438 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
