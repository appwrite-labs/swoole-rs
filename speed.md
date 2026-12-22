# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,619 | 0.9403× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8290× | 0.82× | ✅ |
| timer | 206,288 | 274,530 | 0.7514× | 0.75185× | ✅ |
| app | 130,164 | 139,528 | 0.9329× | 0.92× | ✅ |
| http2 | 19,296 | 21,464 | 0.8990× | 0.92× | ✅ |
| table | 223,481 | 245,934 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,701 | 37,453 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,147 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 362,621 | 426,767 | 0.8497× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,463 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,588 | 64,720 | 0.5190× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,378 | 26,650 | 0.8772× | 0.92× | ✅ |
| sqlite | 23,777 | 25,853 | 0.9197× | 0.92× | ✅ |
| curl | 84,119 | 87,718 | 0.9590× | 0.96× | ✅ |
| dns | 231,923 | 233,655 | 0.9926× | 0.99× | ✅ |
| file | 103,934 | 129,526 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
