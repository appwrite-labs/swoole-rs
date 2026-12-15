# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,290 | 274,518 | 0.7515× | 0.75185× | ✅ |
| app | 130,150 | 139,482 | 0.9331× | 0.92× | ✅ |
| http2 | 19,298 | 21,458 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,869 | 51,618 | 0.9855× | 0.97× | ✅ |
| http-client | 34,737 | 37,443 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,825 | 109,072 | 0.9794× | 0.98× | ✅ |
| wss | 102,154 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,806 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 363,539 | 426,768 | 0.8518× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,393 | 26,654 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,365 | 87,647 | 0.9626× | 0.96× | ✅ |
| dns | 230,758 | 233,741 | 0.9872× | 0.99× | ✅ |
| file | 103,841 | 129,445 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
