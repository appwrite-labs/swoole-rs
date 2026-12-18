# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,489 | 0.8293× | 0.82× | ✅ |
| timer | 206,283 | 274,590 | 0.7512× | 0.75185× | ✅ |
| app | 130,197 | 139,559 | 0.9329× | 0.92× | ✅ |
| http2 | 19,296 | 21,460 | 0.8992× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,695 | 37,452 | 0.9264× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,796 | 0.9534× | 0.94295× | ✅ |
| http2-concurrent | 363,208 | 426,576 | 0.8514× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,558 | 64,698 | 0.5187× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,216 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,391 | 26,650 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,788 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,241 | 87,865 | 0.9588× | 0.96× | ✅ |
| dns | 231,499 | 233,746 | 0.9904× | 0.99× | ✅ |
| file | 103,946 | 129,524 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
