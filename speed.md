# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,259 | 274,594 | 0.7511× | 0.75185× | ✅ |
| app | 130,172 | 139,479 | 0.9333× | 0.92× | ✅ |
| http2 | 19,305 | 21,464 | 0.8994× | 0.92× | ✅ |
| table | 222,964 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,847 | 51,613 | 0.9851× | 0.97× | ✅ |
| http-client | 34,706 | 37,453 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,737 | 8,164 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,799 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,277 | 426,767 | 0.8512× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6608× | 0.67314× | ✅ |
| upload | 417,482 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,566 | 64,698 | 0.5188× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,386 | 26,652 | 0.8775× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,328 | 87,721 | 0.9613× | 0.96× | ✅ |
| dns | 231,151 | 234,079 | 0.9875× | 0.99× | ✅ |
| file | 103,927 | 129,533 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
