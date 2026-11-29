# Third-party code in bevy_simple_effects

The crate is `MIT OR Apache-2.0` (LICENSE-MIT, LICENSE-APACHE). One snippet in it comes from
elsewhere, under its own licence, with its notice kept in the file:

| File | What | From | Licence |
|---|---|---|---|
| `src/sdf.wesl` | `sdf_star`: the signed distance to an n-pointed star | Inigo Quilez, "Star - distance 2D" (`sdStar`), 2019 | MIT |

```
The MIT License
Copyright (c) 2019 Inigo Quilez
Permission is hereby granted, free of charge, to any person obtaining a copy of this software
and associated documentation files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions: The above copyright notice
and this permission notice shall be included in all copies or substantial portions of the
Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE
AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

Everything else (the other distance functions, the presets and their shaders) is the crate's
own. The presets are original effects: each file's header says what inspired it, and none
holds data from a game or another library.
