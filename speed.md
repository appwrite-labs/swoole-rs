# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,618 | 0.9403× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8289× | 0.82× | ✅ |
| timer | 206,278 | 274,565 | 0.7513× | 0.75185× | ✅ |
| app | 130,171 | 139,544 | 0.9328× | 0.92× | ✅ |
| http2 | 19,300 | 21,457 | 0.8995× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,866 | 51,618 | 0.9854× | 0.97× | ✅ |
| http-client | 34,710 | 37,446 | 0.9269× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,799 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,143 | 426,768 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,781 | 0.6604× | 0.67314× | ✅ |
| upload | 417,458 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,275 | 64,415 | 0.5166× | 0.52× | ✅ |
| client | 19,019 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,228 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,391 | 26,651 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,294 | 87,780 | 0.9603× | 0.96× | ✅ |
| dns | 231,002 | 233,932 | 0.9875× | 0.99× | ✅ |
| file | 103,870 | 129,443 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
