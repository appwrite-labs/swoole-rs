# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8290× | 0.82× | ✅ |
| timer | 206,311 | 274,523 | 0.7515× | 0.75185× | ✅ |
| app | 130,174 | 139,593 | 0.9325× | 0.92× | ✅ |
| http2 | 19,305 | 21,463 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,857 | 51,604 | 0.9855× | 0.97× | ✅ |
| http-client | 34,705 | 37,449 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,153 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 362,677 | 426,763 | 0.8498× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,455 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,588 | 64,720 | 0.5190× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,391 | 26,652 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,328 | 87,705 | 0.9615× | 0.96× | ✅ |
| dns | 231,150 | 233,653 | 0.9893× | 0.99× | ✅ |
| file | 103,932 | 129,527 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
