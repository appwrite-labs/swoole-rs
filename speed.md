# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ea370b1` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,606 | 0.9409× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,286 | 274,659 | 0.7511× | 0.75185× | ✅ |
| app | 130,161 | 139,563 | 0.9326× | 0.92× | ✅ |
| http2 | 19,302 | 21,463 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,857 | 51,617 | 0.9853× | 0.97× | ✅ |
| http-client | 34,706 | 37,449 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,146 | 426,767 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,953 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,482 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,559 | 64,691 | 0.5188× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,493 | 0.9408× | 0.93× | ✅ |
| pgsql | 23,384 | 26,651 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,382 | 87,759 | 0.9615× | 0.96× | ✅ |
| dns | 231,479 | 233,874 | 0.9898× | 0.99× | ✅ |
| file | 103,933 | 129,527 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
