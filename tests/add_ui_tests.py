import pathlib, shutil, sys
here = pathlib.Path(__file__).parent; ios = pathlib.Path(sys.argv[1]) / "ios"
(ios / "UITests").mkdir(exist_ok=True)
shutil.copy(here / "PhoneDiveUITests.swift", ios / "UITests")
shutil.copy(here / "LoopbackE2ETests.swift", ios / "Tests/PhoneDiveLogicTests")
p = ios / "project.yml"; s = p.read_text()
assert s.count("schemes:\n") == 1 and s.count("        PhoneDiveActivity: all\n") == 1
s = s.replace("schemes:\n", """  PhoneDiveUITests:
    type: bundle.ui-testing
    platform: iOS
    sources: [UITests]
    dependencies:
      - target: PhoneDive
    settings:
      base:
        GENERATE_INFOPLIST_FILE: YES
        PRODUCT_BUNDLE_IDENTIFIER: com.laimdesigns.phonedive.uitests
schemes:
""").replace("        PhoneDiveActivity: all\n", "        PhoneDiveActivity: all\n    test:\n      targets: [PhoneDiveUITests]\n")
p.write_text(s)
