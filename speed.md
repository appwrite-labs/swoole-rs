# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6db337f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,952 | 15,747 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,058 | 18,697 | 0.9123× | 0.91× | ✅ |
| json | 22,209 | 23,615 | 0.9404× | 0.95× | ✅ |
| service-health | 16,575 | 18,369 | 0.9023× | 0.91× | ✅ |
| websocket | 7,042 | 8,489 | 0.8295× | 0.82× | ✅ |
| timer | 204,039 | 274,543 | 0.7432× | 0.75× | ✅ |
| app | 130,118 | 139,491 | 0.9328× | 0.92× | ✅ |
| http2 | 19,315 | 21,458 | 0.9001× | 0.9× | ✅ |
| table | 222,197 | 245,931 | 0.9035× | 0.91× | ✅ |
| channel | 93,044 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,990 | 33,347 | 0.9893× | 0.98× | ✅ |
| mysql | 50,802 | 51,616 | 0.9842× | 0.97× | ✅ |
| http-client | 34,663 | 37,452 | 0.9255× | 0.93× | ✅ |
| gzip | 194,704 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,085 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,217 | 10,409 | 0.5013× | 0.5× | ✅ |
| udp | 7,731 | 8,163 | 0.9471× | 0.95× | ✅ |
| connect | 18,612 | 20,399 | 0.9124× | 0.89714× | ✅ |
| https | 106,811 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,157 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,086 | 51,698 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,003 | 16,801 | 0.9525× | 0.94295× | ✅ |
| http2-concurrent | 364,031 | 426,767 | 0.8530× | 0.85× | ✅ |
| websocket-64k | 84,989 | 159,952 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,089 | 16,765 | 0.6614× | 0.67× | ✅ |
| upload | 417,456 | 1,260,395 | 0.3312× | 0.34× | ✅ |
| static | 33,471 | 64,615 | 0.5180× | 0.52× | ✅ |
| client | 18,998 | 20,189 | 0.9410× | 0.93× | ✅ |
| socket | 20,196 | 21,497 | 0.9395× | 0.93× | ✅ |
| pgsql | 23,336 | 26,652 | 0.8756× | 0.88× | ✅ |
| sqlite | 23,771 | 25,857 | 0.9193× | 0.92× | ✅ |
| curl | 84,075 | 87,656 | 0.9591× | 0.96× | ✅ |
| dns | 231,015 | 233,655 | 0.9887× | 0.99× | ✅ |
| file | 103,842 | 129,526 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8447×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
