# phonedive-build

Builds an unsigned test copy of [PhoneDive](https://github.com/tamtom/phonedive) that a free Apple Account can sign.

The only changes are in `patch_free_account.py`: the built-in tunnel is removed, and the app uses LocalDevVPN instead. PhoneDive's iOS code is Apache-2.0 licensed; its license and notices ship inside the app.

No API keys, passwords or Apple Account details belong in this repository. Your Gemini key is entered in the app on the iPhone.
