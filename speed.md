# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8290× | 0.82× | ✅ |
| timer | 206,311 | 274,501 | 0.7516× | 0.75185× | ✅ |
| app | 130,157 | 139,591 | 0.9324× | 0.92× | ✅ |
| http2 | 19,303 | 21,461 | 0.8994× | 0.92× | ✅ |
| table | 222,516 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,995 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,866 | 51,615 | 0.9855× | 0.97× | ✅ |
| http-client | 34,739 | 37,446 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,011 | 16,802 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 362,714 | 426,768 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,781 | 0.6603× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,311 | 64,479 | 0.5166× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,385 | 26,652 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,311 | 87,701 | 0.9613× | 0.96× | ✅ |
| dns | 231,408 | 233,944 | 0.9892× | 0.99× | ✅ |
| file | 103,852 | 129,437 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
