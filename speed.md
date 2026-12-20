# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,040 | 8,489 | 0.8293× | 0.82× | ✅ |
| timer | 206,245 | 274,548 | 0.7512× | 0.75185× | ✅ |
| app | 130,173 | 139,540 | 0.9329× | 0.92× | ✅ |
| http2 | 19,298 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,854 | 51,617 | 0.9852× | 0.97× | ✅ |
| http-client | 34,702 | 37,449 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,060 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,793 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,653 | 426,576 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,769 | 0.6606× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,390 | 0.3312× | 0.34× | ✅ |
| static | 33,504 | 64,644 | 0.5183× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,216 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,386 | 26,654 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,785 | 25,853 | 0.9200× | 0.92× | ✅ |
| curl | 84,041 | 87,717 | 0.9581× | 0.96× | ✅ |
| dns | 231,371 | 233,845 | 0.9894× | 0.99× | ✅ |
| file | 103,939 | 129,525 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
