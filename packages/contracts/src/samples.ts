// Written by the tests of crates/contracts: one example of every message, as
// serde writes it. Do not edit it by hand.

import type * as sneck from "./index.ts";

type Requests<T extends { [M in keyof T]: { params: unknown; reply: unknown } }> = {
  [M in keyof T]: { params: T[M]["params"][]; replies: T[M]["reply"][] };
};
type Notices<T extends { [M in keyof T]: { params: unknown } }> = {
  [M in keyof T]: T[M]["params"][];
};

export const interfaceRequests: Requests<sneck.InterfaceRequests> = {
  "app.run": {
    "params": [
      {
        "command": "open-settings"
      },
      {
        "command": "check-for-update"
      },
      {
        "command": "quit"
      }
    ],
    "replies": [
      {
        "message": null
      },
      {
        "message": "This is the newest version"
      },
      {
        "message": null
      }
    ]
  },
  "approval.answer": {
    "params": [
      {
        "choice": "run-and-show",
        "id": "a1"
      }
    ],
    "replies": [
      {}
    ]
  },
  "approval.answer-result": {
    "params": [
      {
        "chat": "c1",
        "send": true,
        "tool_call": "t1"
      },
      {
        "chat": "c1",
        "send": false,
        "tool_call": "t1"
      }
    ],
    "replies": [
      {},
      {}
    ]
  },
  "hello": {
    "params": [
      {
        "protocol": 1
      }
    ],
    "replies": [
      {
        "protocol": 1
      }
    ]
  },
  "operation.confirm": {
    "params": [
      {
        "id": "p1"
      }
    ],
    "replies": [
      {
        "kind": "done",
        "message": "Renamed 12 files",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        }
      }
    ]
  },
  "operation.start": {
    "params": [
      {
        "call": {
          "input": {
            "sources": {},
            "values": {}
          },
          "operation": {
            "action": "convert-currency",
            "extension": null,
            "operation": "convert"
          }
        }
      },
      {
        "call": {
          "input": {
            "sources": {},
            "values": {}
          },
          "operation": {
            "action": "convert-currency",
            "extension": null,
            "operation": "convert"
          }
        }
      },
      {
        "call": {
          "input": {
            "sources": {},
            "values": {}
          },
          "operation": {
            "action": "convert-currency",
            "extension": null,
            "operation": "convert"
          }
        }
      },
      {
        "call": {
          "input": {
            "sources": {},
            "values": {}
          },
          "operation": {
            "action": "convert-currency",
            "extension": null,
            "operation": "convert"
          }
        }
      }
    ],
    "replies": [
      {
        "kind": "done",
        "message": "Renamed 12 files",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        }
      },
      {
        "kind": "opened",
        "message": "Checked off",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        },
        "view": "v1"
      },
      {
        "kind": "needs-confirm",
        "prepared": {
          "call": {
            "confirm": "Hidden item. Use it?",
            "does": "Deletes 3 items, 5.2 MB",
            "input": {
              "sources": {
                "from": "typed"
              },
              "values": {
                "from": "USD"
              }
            },
            "notes": [
              "Size not available"
            ],
            "operation": {
              "action": "convert-currency",
              "extension": null,
              "operation": "convert"
            },
            "reads": [
              {
                "from": "selection",
                "what": "The text you selected, 12 characters"
              }
            ],
            "risk": "change",
            "sends": [
              {
                "inputs": [
                  "from"
                ],
                "to": "www.ecb.europa.eu"
              }
            ],
            "targets": [
              {
                "facts": {
                  "bytes": 640,
                  "changed_at": 1798000000000
                },
                "id": "/tmp/a.txt",
                "kind": "file",
                "name": "a.txt",
                "shown": [
                  "Text file"
                ]
              }
            ],
            "tool_input": {
              "due": {
                "day": "friday"
              },
              "radius": 0.5
            }
          },
          "hold_ms": null,
          "id": "p1",
          "reach": "outside",
          "title": "Convert currency"
        }
      },
      {
        "kind": "needs-confirm",
        "prepared": {
          "call": {
            "confirm": "Hidden item. Use it?",
            "does": "Deletes 3 items, 5.2 MB",
            "input": {
              "sources": {
                "from": "typed"
              },
              "values": {
                "from": "USD"
              }
            },
            "notes": [
              "Size not available"
            ],
            "operation": {
              "action": "convert-currency",
              "extension": null,
              "operation": "convert"
            },
            "reads": [
              {
                "from": "selection",
                "what": "The text you selected, 12 characters"
              }
            ],
            "risk": "change",
            "sends": [
              {
                "inputs": [
                  "from"
                ],
                "to": "www.ecb.europa.eu"
              }
            ],
            "targets": [
              {
                "facts": {
                  "bytes": 640,
                  "changed_at": 1798000000000
                },
                "id": "/tmp/a.txt",
                "kind": "file",
                "name": "a.txt",
                "shown": [
                  "Text file"
                ]
              }
            ],
            "tool_input": {
              "due": {
                "day": "friday"
              },
              "radius": 0.5
            }
          },
          "hold_ms": 1200,
          "id": "p1",
          "reach": "outside",
          "title": "Convert currency"
        }
      }
    ]
  },
  "operation.start-item": {
    "params": [
      {
        "generation": 4,
        "key": "action:flip-a-coin",
        "revision": 2
      }
    ],
    "replies": [
      {
        "kind": "done",
        "message": "Renamed 12 files",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        }
      }
    ]
  },
  "operation.undo": {
    "params": [
      {
        "id": "u1"
      }
    ],
    "replies": [
      {
        "kind": "done",
        "message": "Renamed 12 files",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        }
      }
    ]
  },
  "search.query": {
    "params": [
      {
        "generation": 4,
        "inside": null,
        "text": "conv"
      }
    ],
    "replies": [
      {
        "failed": [],
        "generation": 4,
        "revision": 1,
        "rows": [
          {
            "does": "Gets today's rates and converts here",
            "enter": "Convert",
            "has_more": true,
            "key": "action:convert-currency",
            "leaves": [
              {
                "end": 7,
                "start": 0
              }
            ],
            "matches": [
              {
                "end": 4,
                "start": 0
              }
            ],
            "picture": {
              "dark_source": null,
              "fallback": null,
              "shape": "plain",
              "source": {
                "from": "icon",
                "name": "coins"
              },
              "tint": null
            },
            "reach": "outside",
            "subtitle": null,
            "title": "Convert currency"
          }
        ],
        "waiting_for": [
          "files"
        ]
      }
    ]
  },
  "settings.change": {
    "params": [
      {
        "key": "look.theme",
        "value": "dark"
      },
      {
        "key": "look.theme",
        "value": null
      }
    ],
    "replies": [
      {
        "problems": {
          "look.theme": "unknown variant"
        },
        "values": {
          "hotkey.open": {
            "held": [
              "option"
            ],
            "key": "space"
          },
          "look.theme": "system"
        }
      },
      {
        "problems": {
          "look.theme": "unknown variant"
        },
        "values": {
          "hotkey.open": {
            "held": [
              "option"
            ],
            "key": "space"
          },
          "look.theme": "system"
        }
      }
    ]
  },
  "settings.read": {
    "params": [
      {}
    ],
    "replies": [
      {
        "problems": {
          "look.theme": "unknown variant"
        },
        "values": {
          "hotkey.open": {
            "held": [
              "option"
            ],
            "key": "space"
          },
          "look.theme": "system"
        }
      }
    ]
  },
  "view.pick-files": {
    "params": [
      {
        "field": 1,
        "folders": false,
        "view": "v1"
      },
      {
        "field": 1,
        "folders": false,
        "view": "v1"
      }
    ],
    "replies": [
      {
        "paths": [
          "/tmp/a.txt"
        ]
      },
      {
        "paths": null
      }
    ]
  },
  "view.restart": {
    "params": [
      {
        "view": "v1"
      }
    ],
    "replies": [
      {
        "kind": "opened",
        "message": null,
        "undo": null,
        "view": "v2"
      }
    ]
  },
  "view.used": {
    "params": [
      {
        "event": {
          "generation": 5,
          "handler": "h1",
          "revision": 1,
          "value": {
            "kind": "value",
            "value": "abc"
          },
          "view": "v1"
        }
      }
    ],
    "replies": [
      {
        "kind": "done",
        "message": "Renamed 12 files",
        "undo": {
          "id": "u1",
          "until": 1798000100000,
          "what": "Renamed 12 files"
        }
      }
    ]
  },
  "window.clear": {
    "params": [
      {}
    ],
    "replies": [
      {
        "kept": {
          "fields": {
            "due": {
              "is_date": true,
              "value": ""
            },
            "name": {
              "is_date": false,
              "value": "2026-12-23"
            }
          },
          "search": "re",
          "selected": "red",
          "view": "v1"
        }
      }
    ]
  }
};

export const interfaceNotices: Notices<sneck.InterfaceNotices> = {
  "approval.close": [
    {
      "id": "a1"
    }
  ],
  "approval.close-result": [
    {
      "chat": "c1",
      "tool_call": "t1"
    }
  ],
  "approval.hold": [
    {
      "held": false,
      "id": "a1"
    }
  ],
  "approval.result-shown": [
    {
      "chat": "c1",
      "tool_call": "t1"
    }
  ],
  "approval.show": [
    {
      "card": {
        "call": {
          "confirm": "Hidden item. Use it?",
          "does": "Deletes 3 items, 5.2 MB",
          "input": {
            "sources": {
              "from": "typed"
            },
            "values": {
              "from": "USD"
            }
          },
          "notes": [
            "Size not available"
          ],
          "operation": {
            "action": "convert-currency",
            "extension": null,
            "operation": "convert"
          },
          "reads": [
            {
              "from": "selection",
              "what": "The text you selected, 12 characters"
            }
          ],
          "risk": "change",
          "sends": [
            {
              "inputs": [
                "from"
              ],
              "to": "www.ecb.europa.eu"
            }
          ],
          "targets": [
            {
              "facts": {
                "bytes": 640,
                "changed_at": 1798000000000
              },
              "id": "/tmp/a.txt",
              "kind": "file",
              "name": "a.txt",
              "shown": [
                "Text file"
              ]
            }
          ],
          "tool_input": {
            "due": {
              "day": "friday"
            },
            "radius": 0.5
          }
        },
        "expires_at": 1798000300000,
        "id": "a1",
        "number": "4F2A",
        "question": {
          "asked": "What is 100 dollars in rupees?",
          "choices": [
            "run-and-show",
            "run-and-send",
            "skip",
            "stop"
          ],
          "earlier": [
            {
              "ended": "worked",
              "left_at": 1798000000000,
              "title": "Your question went to Qwen"
            },
            {
              "ended": "failed",
              "left_at": 1798000001000,
              "title": "Convert currency"
            },
            {
              "ended": "unclear",
              "left_at": null,
              "title": "Move the notes"
            }
          ],
          "model": "Qwen",
          "result_goes_to": "192.168.1.20:11434",
          "step": 2,
          "title": "Convert currency"
        },
        "reach": "outside"
      }
    }
  ],
  "approval.show-result": [
    {
      "chat": "c1",
      "goes_to": "192.168.1.20:11434",
      "message": "Found 2 addresses",
      "model": "Qwen",
      "model_gets": {
        "kind": "output",
        "output": {
          "text": "Two addresses",
          "values": {
            "count": 2
          }
        }
      },
      "stays_here": null,
      "title": "Extract links and emails",
      "tool_call": "t1"
    },
    {
      "chat": "c1",
      "goes_to": null,
      "message": "Found 2 addresses",
      "model": "Qwen",
      "model_gets": {
        "kind": "worked"
      },
      "stays_here": {
        "text": "a new password",
        "values": {
          "count": 2
        }
      },
      "title": "Extract links and emails",
      "tool_call": "t1"
    },
    {
      "chat": "c1",
      "goes_to": null,
      "message": "Found 2 addresses",
      "model": "Qwen",
      "model_gets": {
        "kind": "failed",
        "message": "This took too long"
      },
      "stays_here": null,
      "title": "Extract links and emails",
      "tool_call": "t1"
    }
  ],
  "approval.shown": [
    {
      "id": "a1"
    }
  ],
  "cancel": [
    {
      "id": 3
    }
  ],
  "operation.drop": [
    {
      "id": "p1"
    }
  ],
  "operation.hold": [
    {
      "held": true,
      "id": "p1"
    }
  ],
  "operation.sent": [
    {
      "inputs": [],
      "operation": {
        "action": "convert-currency",
        "extension": null,
        "operation": "convert"
      },
      "started_by": {
        "generation": 4,
        "key": "action:convert-currency",
        "kind": "item"
      },
      "to": "www.ecb.europa.eu"
    },
    {
      "inputs": [],
      "operation": {
        "action": "convert-currency",
        "extension": null,
        "operation": "convert"
      },
      "started_by": {
        "handler": "h1",
        "kind": "view",
        "view": "v1"
      },
      "to": "www.ecb.europa.eu"
    },
    {
      "inputs": [],
      "operation": {
        "action": "convert-currency",
        "extension": null,
        "operation": "convert"
      },
      "started_by": null,
      "to": "www.ecb.europa.eu"
    }
  ],
  "operation.shown": [
    {
      "id": "p1"
    }
  ],
  "overlay.draw": [
    {
      "overlay": {
        "crosses": {
          "height": 72,
          "width": 480
        },
        "drawing": "parade",
        "length_ms": 3000,
        "motion": {
          "every_ms": 500,
          "kind": "steps"
        },
        "over_full_screen": "hides",
        "screen": 1
      }
    }
  ],
  "search.clear": [
    {
      "to_top": true,
      "view": null
    },
    {
      "to_top": true,
      "view": "v1"
    }
  ],
  "search.results": [
    {
      "failed": [
        {
          "name": "files",
          "problem": {
            "code": "timed-out",
            "may_have_happened": false
          }
        }
      ],
      "generation": 4,
      "revision": 2,
      "rows": [
        {
          "does": "Gets today's rates and converts here",
          "enter": "Convert",
          "has_more": true,
          "key": "action:convert-currency",
          "leaves": [
            {
              "end": 7,
              "start": 0
            }
          ],
          "matches": [
            {
              "end": 4,
              "start": 0
            }
          ],
          "picture": {
            "dark_source": null,
            "fallback": null,
            "shape": "plain",
            "source": {
              "from": "icon",
              "name": "coins"
            },
            "tint": null
          },
          "reach": "outside",
          "subtitle": null,
          "title": "Convert currency"
        }
      ],
      "waiting_for": []
    }
  ],
  "strip.gone": [
    {
      "number": 1,
      "pressed": "h1",
      "view": "v1"
    },
    {
      "number": 1,
      "pressed": null,
      "view": "v1"
    }
  ],
  "strip.show": [
    {
      "message": "Renamed 12 files",
      "offer": null,
      "undo": {
        "id": "u1",
        "until": 1798000100000,
        "what": "Renamed 12 files"
      }
    },
    {
      "message": "Saved the color",
      "offer": {
        "buttons": [
          {
            "on_press": "h1",
            "title": "Open it"
          }
        ],
        "number": 1,
        "view": "v1"
      },
      "undo": null
    }
  ],
  "strip.size": [
    {
      "height": 96
    }
  ],
  "view.changed": [
    {
      "effects": {
        "h1": {
          "does": "Gets today's rates and converts here",
          "leaves": [
            "from"
          ],
          "reach": "outside"
        }
      },
      "update": {
        "changes": [
          {
            "change": "put",
            "node": {
              "children": [
                1
              ],
              "id": 0,
              "kind": "list",
              "on_more": null,
              "on_select": null,
              "search": null,
              "selected": null,
              "shows_detail": false,
              "title": null
            }
          },
          {
            "change": "put",
            "node": {
              "accessories": [],
              "children": [],
              "hint": null,
              "id": 1,
              "key": "red",
              "keywords": [],
              "kind": "list-item",
              "picture": null,
              "picture_hint": null,
              "preview": null,
              "subtitle": null,
              "subtitle_hint": null,
              "title": "Red",
              "title_hint": null
            }
          },
          {
            "change": "roots",
            "ids": [
              0
            ]
          }
        ],
        "generation": 5,
        "revision": 1,
        "view": "v1"
      }
    }
  ],
  "view.closed": [
    {
      "view": "v1"
    }
  ],
  "view.leave": [
    {
      "kept": {
        "fields": {
          "due": {
            "is_date": true,
            "value": ""
          },
          "name": {
            "is_date": false,
            "value": "2026-12-23"
          }
        },
        "search": "re",
        "selected": "red",
        "view": "v1"
      },
      "page": 2
    },
    {
      "kept": {
        "fields": {
          "due": {
            "is_date": true,
            "value": ""
          },
          "name": {
            "is_date": false,
            "value": "2026-12-23"
          }
        },
        "search": "re",
        "selected": "red",
        "view": "v1"
      },
      "page": null
    }
  ],
  "view.lost": [
    {
      "view": "v1"
    }
  ],
  "view.open-link": [
    {
      "url": "https://example.com/a",
      "view": "v1"
    }
  ],
  "view.opened": [
    {
      "kept": null,
      "owner": {
        "action": "flip-a-coin",
        "kind": "action"
      },
      "title": "Flip a coin",
      "view": "v1"
    },
    {
      "kept": {
        "fields": {
          "due": {
            "is_date": true,
            "value": ""
          },
          "name": {
            "is_date": false,
            "value": "2026-12-23"
          }
        },
        "search": "re",
        "selected": "red",
        "view": "v1"
      },
      "owner": {
        "command": "search",
        "extension": "http.cat",
        "kind": "extension"
      },
      "title": "Flip a coin",
      "view": "v1"
    }
  ],
  "view.toast": [
    {
      "number": 1,
      "toast": {
        "buttons": [
          {
            "keys": {
              "held": [
                "command",
                "shift"
              ],
              "key": "k"
            },
            "on_press": "h1",
            "title": "Try again"
          }
        ],
        "kind": "failure",
        "text": "Try it again",
        "title": "Could not copy"
      },
      "view": "v1"
    },
    {
      "number": 1,
      "toast": null,
      "view": "v1"
    }
  ],
  "view.toast-closed": [
    {
      "number": 1,
      "view": "v1"
    }
  ],
  "window.ask-permission": [
    {
      "app": {
        "id": "com.example.editor",
        "name": "Editor",
        "path": null
      },
      "permission": "automation-finder"
    }
  ],
  "window.hide": [
    {}
  ],
  "window.look-changed": [
    {
      "look": {
        "clock_24": true,
        "less_transparency": false,
        "material": "solid",
        "more_contrast": false,
        "reduced_motion": false,
        "scheduled": true,
        "theme": "dark"
      }
    }
  ],
  "window.shown": [
    {
      "look": {
        "clock_24": true,
        "less_transparency": false,
        "material": "solid",
        "more_contrast": false,
        "reduced_motion": false,
        "scheduled": true,
        "theme": "dark"
      },
      "message": null,
      "search": "conv",
      "system": "macos",
      "system_version": [
        26,
        5
      ]
    }
  ]
};

export const extensionRequests: Requests<sneck.ExtensionRequests> = {
  "apps.front": {
    "params": [
      {}
    ],
    "replies": [
      {
        "id": "com.example.editor",
        "name": "Editor",
        "path": null
      }
    ]
  },
  "apps.list": {
    "params": [
      {
        "that_open": "/tmp/a.txt"
      }
    ],
    "replies": [
      {
        "apps": [
          {
            "id": "com.example.editor",
            "name": "Editor",
            "path": null
          }
        ]
      }
    ]
  },
  "apps.open": {
    "params": [
      {
        "what": "https://example.com",
        "with": "com.example.editor"
      }
    ],
    "replies": [
      {}
    ]
  },
  "apps.usual": {
    "params": [
      {
        "what": "/tmp/a.txt"
      },
      {
        "what": "/tmp/a.txt"
      }
    ],
    "replies": [
      {
        "app": {
          "id": "com.example.editor",
          "name": "Editor",
          "path": null
        }
      },
      {
        "app": null
      }
    ]
  },
  "clipboard.clear": {
    "params": [
      {}
    ],
    "replies": [
      {}
    ]
  },
  "clipboard.copy": {
    "params": [
      {
        "item": {
          "file": null,
          "html": null,
          "text": "copied"
        },
        "secret": true
      }
    ],
    "replies": [
      {}
    ]
  },
  "clipboard.paste": {
    "params": [
      {
        "item": {
          "file": null,
          "html": null,
          "text": "copied"
        }
      }
    ],
    "replies": [
      {}
    ]
  },
  "clipboard.read": {
    "params": [
      {
        "steps_back": 0
      }
    ],
    "replies": [
      {
        "file": null,
        "html": null,
        "text": "copied"
      }
    ]
  },
  "clipboard.read-selection": {
    "params": [
      {}
    ],
    "replies": [
      {
        "text": "selected"
      }
    ]
  },
  "command.launch": {
    "params": [
      {
        "arguments": {},
        "command": "search",
        "context": null,
        "extension": {
          "name": "colors",
          "owner": "somebody"
        },
        "fallback_text": "red",
        "reason": "background"
      }
    ],
    "replies": [
      {}
    ]
  },
  "command.run": {
    "params": [
      {
        "arguments": {
          "name": "red"
        },
        "command": "search",
        "context": {
          "color": "red"
        },
        "draft": {
          "due": {
            "is_date": true,
            "value": ""
          },
          "name": {
            "is_date": false,
            "value": "2026-12-23"
          }
        },
        "fallback_text": null,
        "mode": "view",
        "reason": "person",
        "start": {
          "assets": "/tmp/built/assets",
          "bundle": "/tmp/built/search.js",
          "extension": "color-names",
          "large_text": false,
          "name": {
            "name": "colors",
            "owner": "somebody"
          },
          "preferences": {
            "editor": {
              "bundleId": "com.example.editor",
              "name": "Editor",
              "path": "/Applications/Editor.app"
            },
            "short": true
          },
          "support": "/tmp/support",
          "theme": "light"
        },
        "view": "v1"
      }
    ],
    "replies": [
      {}
    ]
  },
  "command.run-tool": {
    "params": [
      {
        "input": {
          "color": "red"
        },
        "start": {
          "assets": "/tmp/built/assets",
          "bundle": "/tmp/built/search.js",
          "extension": "color-names",
          "large_text": false,
          "name": {
            "name": "colors",
            "owner": "somebody"
          },
          "preferences": {
            "editor": {
              "bundleId": "com.example.editor",
              "name": "Editor",
              "path": "/Applications/Editor.app"
            },
            "short": true
          },
          "support": "/tmp/support",
          "theme": "light"
        },
        "tool": "search"
      }
    ],
    "replies": [
      {
        "value": {
          "color": "red"
        }
      }
    ]
  },
  "files.reveal": {
    "params": [
      {
        "path": "/tmp/a.txt"
      }
    ],
    "replies": [
      {}
    ]
  },
  "files.selected": {
    "params": [
      {}
    ],
    "replies": [
      {
        "paths": [
          "/tmp/a.txt"
        ]
      }
    ]
  },
  "files.trash": {
    "params": [
      {
        "paths": [
          "/tmp/a.txt"
        ]
      }
    ],
    "replies": [
      {}
    ]
  },
  "hello": {
    "params": [
      {
        "protocol": 1
      }
    ],
    "replies": [
      {
        "protocol": 1
      }
    ]
  },
  "offer.quick-link": {
    "params": [
      {
        "link": "https://example.com/?q={text}",
        "title": "Search the docs",
        "with": null
      }
    ],
    "replies": [
      {}
    ]
  },
  "offer.snippet": {
    "params": [
      {
        "keyword": "bw",
        "text": "Best wishes",
        "title": null
      }
    ],
    "replies": [
      {}
    ]
  },
  "storage.change": {
    "params": [
      {
        "key": "last",
        "value": 1.5
      }
    ],
    "replies": [
      {}
    ]
  },
  "storage.clear": {
    "params": [
      {}
    ],
    "replies": [
      {}
    ]
  },
  "storage.read": {
    "params": [
      {
        "key": null
      }
    ],
    "replies": [
      {
        "values": {
          "last": 1.5
        }
      }
    ]
  },
  "window.clear-search": {
    "params": [
      {
        "to_top": true
      }
    ],
    "replies": [
      {}
    ]
  },
  "window.close": {
    "params": [
      {
        "clears_search": true,
        "next_open": "usual"
      }
    ],
    "replies": [
      {}
    ]
  },
  "window.leave": {
    "params": [
      {
        "clears_search": true
      }
    ],
    "replies": [
      {}
    ]
  },
  "window.open-preferences": {
    "params": [
      {
        "of_command": false
      }
    ],
    "replies": [
      {}
    ]
  },
  "window.say": {
    "params": [
      {
        "buttons": [
          {
            "on_press": "h1",
            "title": "Open it"
          }
        ],
        "clears_search": true,
        "next_open": "main-search",
        "number": 1,
        "text": "Copied"
      }
    ],
    "replies": [
      {}
    ]
  }
};

export const extensionNotices: Notices<sneck.ExtensionNotices> = {
  "cancel": [
    {
      "id": 3
    }
  ],
  "command.describe": [
    {
      "subtitle": "3 new"
    }
  ],
  "command.failed": [
    {
      "message": "x is not a function",
      "stack": null
    }
  ],
  "command.stop": [
    {}
  ],
  "view.back": [
    {
      "page": 2
    }
  ],
  "view.changed": [
    {
      "submitted": null,
      "update": {
        "changes": [
          {
            "change": "put",
            "node": {
              "children": [
                1
              ],
              "id": 0,
              "kind": "list",
              "on_more": null,
              "on_select": null,
              "search": null,
              "selected": null,
              "shows_detail": false,
              "title": null
            }
          },
          {
            "change": "put",
            "node": {
              "accessories": [],
              "children": [],
              "hint": null,
              "id": 1,
              "key": "red",
              "keywords": [],
              "kind": "list-item",
              "picture": null,
              "picture_hint": null,
              "preview": null,
              "subtitle": null,
              "subtitle_hint": null,
              "title": "Red",
              "title_hint": null
            }
          },
          {
            "change": "roots",
            "ids": [
              0
            ]
          }
        ],
        "generation": 5,
        "revision": 1,
        "view": "v1"
      }
    },
    {
      "submitted": true,
      "update": {
        "changes": [
          {
            "change": "put",
            "node": {
              "children": [
                1
              ],
              "id": 0,
              "kind": "list",
              "on_more": null,
              "on_select": null,
              "search": null,
              "selected": null,
              "shows_detail": false,
              "title": null
            }
          },
          {
            "change": "put",
            "node": {
              "accessories": [],
              "children": [],
              "hint": null,
              "id": 1,
              "key": "red",
              "keywords": [],
              "kind": "list-item",
              "picture": null,
              "picture_hint": null,
              "preview": null,
              "subtitle": null,
              "subtitle_hint": null,
              "title": "Red",
              "title_hint": null
            }
          },
          {
            "change": "roots",
            "ids": [
              0
            ]
          }
        ],
        "generation": 5,
        "revision": 1,
        "view": "v1"
      }
    },
    {
      "submitted": false,
      "update": {
        "changes": [
          {
            "change": "put",
            "node": {
              "children": [
                1
              ],
              "id": 0,
              "kind": "list",
              "on_more": null,
              "on_select": null,
              "search": null,
              "selected": null,
              "shows_detail": false,
              "title": null
            }
          },
          {
            "change": "put",
            "node": {
              "accessories": [],
              "children": [],
              "hint": null,
              "id": 1,
              "key": "red",
              "keywords": [],
              "kind": "list-item",
              "picture": null,
              "picture_hint": null,
              "preview": null,
              "subtitle": null,
              "subtitle_hint": null,
              "title": "Red",
              "title_hint": null
            }
          },
          {
            "change": "roots",
            "ids": [
              0
            ]
          }
        ],
        "generation": 5,
        "revision": 1,
        "view": "v1"
      }
    }
  ],
  "view.toast": [
    {
      "number": 1,
      "toast": {
        "buttons": [
          {
            "keys": {
              "held": [
                "command",
                "shift"
              ],
              "key": "k"
            },
            "on_press": "h1",
            "title": "Try again"
          }
        ],
        "kind": "failure",
        "text": "Try it again",
        "title": "Could not copy"
      }
    },
    {
      "number": 1,
      "toast": null
    }
  ],
  "view.toast-closed": [
    {
      "number": 1
    }
  ],
  "view.used": [
    {
      "event": {
        "generation": 5,
        "handler": "h1",
        "revision": 1,
        "value": {
          "kind": "value",
          "value": "abc"
        },
        "view": "v1"
      }
    }
  ],
  "window.message-gone": [
    {
      "number": 1,
      "pressed": "h1"
    },
    {
      "number": 1,
      "pressed": null
    }
  ]
};

export const builderRequests: Requests<sneck.BuilderRequests> = {
  "build.extension": {
    "params": [
      {
        "commit": "0123456789abcdef0123456789abcdef01234567",
        "extension": "color-names",
        "output": "/tmp/output",
        "prebuilt": [
          {
            "file": "/tmp/prebuilt/ports.exe",
            "folder": "rust",
            "hash": "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae"
          }
        ],
        "source": "/tmp/source",
        "system": "windows"
      }
    ],
    "replies": [
      {
        "commands": {
          "search": "search.js"
        },
        "raycast_addresses": [],
        "tools": {
          "search": {
            "asks": true,
            "description": "Finds a color by its name",
            "file": "tools/search.js",
            "input": {
              "type": "object"
            }
          }
        },
        "warnings": [
          "AI.ask is not supported yet"
        ]
      }
    ]
  },
  "hello": {
    "params": [
      {
        "protocol": 1
      }
    ],
    "replies": [
      {
        "protocol": 1
      }
    ]
  }
};

export const builderNotices: Notices<sneck.BuilderNotices> = {
  "build.progress": [
    {
      "done": 1,
      "text": "Bundling search",
      "total": 4
    }
  ],
  "cancel": [
    {
      "id": 3
    }
  ]
};

export const actionSpecSamples: sneck.ActionSpec[] = [
  {
    "credits": [],
    "does": "Shows the item count first, then permanently deletes everything in it",
    "enter": "Empty",
    "group": "system",
    "icon": "trash-2",
    "id": "empty-the-trash-or-recycle-bin",
    "keywords": [],
    "kind": "useful",
    "number": 33,
    "operations": [
      {
        "ai": "offered",
        "ai_description": "Permanently deletes everything in the Trash or Recycle Bin.",
        "as_you_type": false,
        "id": "empty",
        "input": [],
        "launcher": "stays",
        "opens": [],
        "output": {
          "secret": false,
          "text": false,
          "values": [
            "deleted",
            "left"
          ]
        },
        "permissions": [
          {
            "optional": false,
            "permission": "automation-finder"
          }
        ],
        "reads": [
          "file-names"
        ],
        "risk": "destroy",
        "sends_to": [],
        "state": "ready",
        "timeout_ms": 120000,
        "title": null,
        "unlisted": false
      }
    ],
    "platforms": [
      "macos",
      "windows"
    ],
    "reach": "computer",
    "title": {
      "macos": "Empty the Trash",
      "windows": "Empty the Recycle Bin"
    },
    "undo": false,
    "view": "none"
  },
  {
    "credits": [],
    "does": "Opens a web address or another app",
    "enter": "Open",
    "group": "launcher",
    "icon": "external-link",
    "id": "open-link",
    "keywords": [],
    "kind": "core",
    "number": null,
    "operations": [
      {
        "ai": "no",
        "ai_description": null,
        "as_you_type": false,
        "id": "open",
        "input": [
          {
            "about": null,
            "accepts": {
              "kind": "text",
              "lines": false,
              "longest": 4194304
            },
            "default": null,
            "fill_from": [],
            "label": "Link",
            "name": "link",
            "optional": false
          }
        ],
        "launcher": "hides-first",
        "opens": [
          "mail",
          "settings",
          "app"
        ],
        "output": {
          "secret": false,
          "text": false,
          "values": []
        },
        "permissions": [],
        "reads": [],
        "risk": "change",
        "sends_to": [
          {
            "host": {
              "of_input": "link"
            },
            "inputs": [
              "link"
            ]
          }
        ],
        "state": "ready",
        "timeout_ms": 5000,
        "title": null,
        "unlisted": false
      }
    ],
    "platforms": [
      "macos",
      "windows"
    ],
    "reach": "unseen",
    "title": "Open a link",
    "undo": false,
    "view": "none"
  }
];

export const eventValueSamples: sneck.EventValue[] = [
  {
    "kind": "none"
  },
  {
    "kind": "value",
    "value": "abc"
  },
  {
    "kind": "form",
    "values": {
      "first name.0": "abc"
    }
  },
  {
    "kind": "answer",
    "remember": false,
    "yes": true
  }
];

export const frameSamples: sneck.Frame[] = [
  {
    "id": 1,
    "jsonrpc": "2.0",
    "method": "hello",
    "params": {
      "any": [
        "thing",
        1.5,
        false
      ]
    }
  },
  {
    "jsonrpc": "2.0",
    "method": "cancel",
    "params": {
      "any": [
        "thing",
        1.5,
        false
      ]
    }
  },
  {
    "id": 1,
    "jsonrpc": "2.0",
    "result": {
      "any": [
        "thing",
        1.5,
        false
      ]
    }
  },
  {
    "error": {
      "code": -32001,
      "data": {
        "code": "cancelled"
      },
      "message": "This was stopped"
    },
    "id": null,
    "jsonrpc": "2.0"
  }
];

export const inputSamples: sneck.Input[] = [
  {
    "sources": {
      "all": "default",
      "count": "assistant",
      "files": "files",
      "text": "typed"
    },
    "values": {
      "all": true,
      "count": -3,
      "files": [
        "/tmp/a",
        "/tmp/b"
      ],
      "text": "a 😀"
    }
  }
];

export const inputFieldSamples: sneck.InputField[] = [
  {
    "about": "What to use",
    "accepts": {
      "kind": "text",
      "lines": true,
      "longest": 500
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "kind": "integer",
      "max": 6,
      "min": 1
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "kind": "decimal"
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "kind": "flag"
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "kind": "choice",
      "options": [
        {
          "title": "Upper case",
          "value": "upper"
        }
      ]
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "folders": true,
      "kind": "files",
      "most": 500
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  },
  {
    "about": "What to use",
    "accepts": {
      "kind": "texts",
      "most": 100
    },
    "default": null,
    "fill_from": [
      "selection"
    ],
    "label": "Value",
    "name": "value",
    "optional": true
  }
];

export const loadStateSamples: sneck.LoadState[] = [
  {
    "state": "ready"
  },
  {
    "state": "loading"
  },
  {
    "state": "partial",
    "still_working": true,
    "why": "Still looking in files"
  },
  {
    "problem": {
      "code": "cancelled"
    },
    "state": "failed"
  }
];

export const networkLogEntrySamples: sneck.NetworkLogEntry[] = [
  {
    "at": 1798000000000,
    "host": "www.ecb.europa.eu",
    "operation": {
      "action": "convert-currency",
      "extension": null,
      "operation": "convert"
    },
    "received_bytes": 1800,
    "sent_bytes": 210,
    "status": 200
  }
];

export const nodeSamples: sneck.Node[] = [
  {
    "children": [
      101
    ],
    "id": 1,
    "kind": "list",
    "on_more": null,
    "on_select": "h1",
    "search": {
      "filter": "owner",
      "hint": "Find a color",
      "on_change": "h1",
      "text": null,
      "wait_for_pause": true
    },
    "selected": "red",
    "shows_detail": true,
    "title": "Colors"
  },
  {
    "children": [
      102
    ],
    "id": 2,
    "kind": "section",
    "layout": {
      "columns": 5,
      "fit": "contain",
      "inset": "small",
      "shape": [
        16,
        9
      ]
    },
    "subtitle": null,
    "title": "Warm"
  },
  {
    "accessories": [
      {
        "date": 1798000000000,
        "hint": "Added today",
        "is_tag": true,
        "picture": null,
        "text": "new",
        "tint": {
          "hue": "red",
          "kind": "named"
        }
      }
    ],
    "children": [
      103
    ],
    "hint": null,
    "id": 3,
    "key": "red",
    "keywords": [
      "warm"
    ],
    "kind": "list-item",
    "picture": {
      "dark_source": null,
      "fallback": null,
      "shape": "plain",
      "source": {
        "from": "icon",
        "name": "coins"
      },
      "tint": null
    },
    "picture_hint": null,
    "preview": "/tmp/red.png",
    "subtitle": "#FF0000",
    "subtitle_hint": null,
    "title": "Red",
    "title_hint": "One of the three basic colors of a screen"
  },
  {
    "children": [
      104
    ],
    "id": 4,
    "kind": "empty",
    "picture": {
      "dark_source": null,
      "fallback": null,
      "shape": "plain",
      "source": {
        "from": "icon",
        "name": "coins"
      },
      "tint": null
    },
    "text": null,
    "title": "No colors"
  },
  {
    "children": [
      105
    ],
    "id": 5,
    "kind": "grid",
    "layout": {
      "columns": 5,
      "fit": "contain",
      "inset": "small",
      "shape": [
        16,
        9
      ]
    },
    "on_more": "h1",
    "on_select": null,
    "search": null,
    "selected": null,
    "title": null
  },
  {
    "accessory": {
      "date": null,
      "hint": "Added today",
      "is_tag": false,
      "picture": {
        "dark_source": null,
        "fallback": null,
        "shape": "plain",
        "source": {
          "from": "icon",
          "name": "coins"
        },
        "tint": null
      },
      "text": null,
      "tint": null
    },
    "children": [
      106
    ],
    "id": 6,
    "key": "red",
    "keywords": [],
    "kind": "grid-item",
    "picture": {
      "dark_source": null,
      "fallback": null,
      "shape": "plain",
      "source": {
        "from": "icon",
        "name": "coins"
      },
      "tint": null
    },
    "picture_words": "A red square",
    "preview": null,
    "subtitle": null,
    "title": "Red"
  },
  {
    "children": [
      107
    ],
    "id": 7,
    "keeps_draft": true,
    "kind": "form",
    "link": {
      "text": "How to name one",
      "url": "https://example.com/names"
    },
    "on_change": "h1",
    "title": "New color"
  },
  {
    "children": [
      108
    ],
    "default": "Red",
    "error": null,
    "hint": null,
    "id": 8,
    "info": null,
    "kind": "text-field",
    "label": "Name",
    "lines": false,
    "markdown": false,
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "secret": true,
    "value": null
  },
  {
    "children": [
      109
    ],
    "default": null,
    "error": null,
    "id": 9,
    "info": null,
    "kind": "checkbox",
    "label": "Name",
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "text": "Warm",
    "value": true
  },
  {
    "children": [
      110
    ],
    "default": null,
    "earliest": "2026-01-01",
    "error": null,
    "id": 10,
    "info": null,
    "kind": "date-field",
    "label": "Name",
    "latest": null,
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "value": "2026-12-23T14:00",
    "with_time": true
  },
  {
    "children": [
      111
    ],
    "default": null,
    "error": null,
    "id": 11,
    "info": null,
    "kind": "dropdown",
    "label": "Name",
    "loading": false,
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "search": {
      "filter": "owner",
      "hint": "Find a color",
      "on_change": "h1",
      "text": null,
      "wait_for_pause": true
    },
    "value": "red"
  },
  {
    "children": [
      112
    ],
    "id": 12,
    "keywords": [],
    "kind": "dropdown-item",
    "picture": null,
    "title": "Red",
    "value": "red"
  },
  {
    "children": [
      113
    ],
    "default": null,
    "error": null,
    "hint": null,
    "id": 13,
    "info": null,
    "kind": "tag-picker",
    "label": "Name",
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "value": [
      "red"
    ]
  },
  {
    "children": [
      114
    ],
    "default": [
      "/tmp/a.png"
    ],
    "error": null,
    "files": true,
    "folders": false,
    "hidden_files": false,
    "id": 14,
    "info": null,
    "kind": "file-picker",
    "label": "Name",
    "name": "name",
    "on_change": "h1",
    "on_focus": "h1",
    "on_leave": null,
    "remembers": false,
    "several": true,
    "value": null
  },
  {
    "children": [
      115
    ],
    "id": 15,
    "kind": "form-text",
    "text": "Pick a name that says something",
    "title": null
  },
  {
    "children": [
      116
    ],
    "id": 16,
    "kind": "detail",
    "loading": false,
    "loads_pictures": true,
    "markdown": "# Red\n\n**Warm** ![A coin](sneck-picture:/0)",
    "pictures": [
      {
        "dark_source": null,
        "fallback": null,
        "height": null,
        "shape": "plain",
        "source": {
          "from": "icon",
          "name": "coins"
        },
        "tint": null,
        "width": 250
      }
    ],
    "title": null
  },
  {
    "children": [
      117
    ],
    "id": 17,
    "kind": "exact-text",
    "label": "Result",
    "marks": [
      {
        "end": 11,
        "label": "Match",
        "start": 7,
        "tone": "success"
      }
    ],
    "monospaced": true,
    "text": "Red 😀 blue"
  },
  {
    "children": [
      118
    ],
    "id": 18,
    "kind": "drawing",
    "name": "coin",
    "on_result": null,
    "values": {
      "heads": true
    },
    "words": "Heads"
  },
  {
    "children": [
      119
    ],
    "id": 19,
    "kind": "notice",
    "text": "This is an estimate",
    "tone": "warning"
  },
  {
    "children": [
      120
    ],
    "id": 20,
    "kind": "divider"
  },
  {
    "children": [
      121
    ],
    "id": 21,
    "kind": "metadata"
  },
  {
    "children": [
      122
    ],
    "id": 22,
    "kind": "metadata-text",
    "label": "Name",
    "picture": null,
    "text": "Red",
    "tint": {
      "dark": "#FF888880",
      "kind": "exact",
      "light": "#AA0000"
    }
  },
  {
    "children": [
      123
    ],
    "id": 23,
    "kind": "metadata-link",
    "label": "Source",
    "text": "The list",
    "url": "https://example.com"
  },
  {
    "children": [
      124
    ],
    "id": 24,
    "kind": "metadata-tags",
    "label": "Tags"
  },
  {
    "children": [
      125
    ],
    "id": 25,
    "kind": "tag",
    "on_press": "h1",
    "picture": null,
    "text": "warm",
    "tint": {
      "hue": "orange",
      "kind": "named"
    }
  },
  {
    "children": [
      126
    ],
    "id": 26,
    "kind": "action-panel",
    "title": "Red"
  },
  {
    "children": [
      127
    ],
    "id": 27,
    "kind": "panel-section",
    "title": null
  },
  {
    "children": [
      128
    ],
    "id": 28,
    "keys": {
      "held": [
        "command",
        "shift"
      ],
      "key": "k"
    },
    "kind": "panel-menu",
    "loading": false,
    "on_open": "h1",
    "picture": null,
    "search": {
      "filter": "owner",
      "hint": "Find a color",
      "on_change": "h1",
      "text": null,
      "wait_for_pause": true
    },
    "selected": true,
    "title": "Copy as"
  },
  {
    "children": [
      129
    ],
    "id": 29,
    "keys": null,
    "kind": "panel-action",
    "on_run": "h1",
    "picks_date": {
      "earliest": "2026-12-24T00:00",
      "latest": null,
      "with_time": true
    },
    "picture": {
      "dark_source": null,
      "fallback": null,
      "shape": "plain",
      "source": {
        "from": "icon",
        "name": "coins"
      },
      "tint": null
    },
    "selected": false,
    "style": "danger",
    "submits": false,
    "title": "Remove"
  }
];

export const outputSamples: sneck.Output[] = [
  {
    "text": "9279.47 INR",
    "values": {
      "saved": true
    }
  }
];

export const pictureSamples: sneck.Picture[] = [
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "icon",
      "name": "coins"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "extension": "color-names",
      "from": "asset",
      "path": "assets/icon.png"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "file",
      "path": "/tmp/a.png"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "file-icon",
      "path": "/tmp/a.png"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "app": "com.example.editor",
      "from": "app-icon"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "web",
      "url": "https://example.com/a.png"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "base64": "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=",
      "from": "data",
      "media_type": "image/svg+xml"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "text",
      "text": "😀"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "from": "drawing",
      "name": "coin"
    },
    "tint": null
  },
  {
    "dark_source": null,
    "fallback": null,
    "shape": "plain",
    "source": {
      "color": {
        "dark": null,
        "kind": "exact",
        "light": "#112233"
      },
      "from": "swatch"
    },
    "tint": null
  },
  {
    "dark_source": {
      "from": "web",
      "url": "https://example.com/c.png"
    },
    "fallback": {
      "from": "icon",
      "name": "image"
    },
    "shape": "circle",
    "source": {
      "from": "web",
      "url": "https://example.com/b.png"
    },
    "tint": {
      "hue": "green",
      "kind": "named"
    }
  }
];

export const problemSamples: sneck.Problem[] = [
  {
    "changes": [
      {
        "target": "The Trash",
        "what": {
          "kind": "missing"
        }
      },
      {
        "target": "The Trash",
        "what": {
          "kind": "new"
        }
      },
      {
        "target": "The Trash",
        "what": {
          "before": 3,
          "kind": "fact",
          "name": "items",
          "now": null
        }
      }
    ],
    "code": "changed"
  },
  {
    "code": "invalid-input",
    "field": "links",
    "message": "It did not work"
  },
  {
    "code": "nothing-to-do",
    "message": "It did not work"
  },
  {
    "code": "unsupported",
    "message": "It did not work"
  },
  {
    "app": {
      "id": "com.example.editor",
      "name": "Editor",
      "path": null
    },
    "code": "permission-missing",
    "permission": "automation-finder"
  },
  {
    "code": "blocked",
    "message": "It did not work"
  },
  {
    "code": "failed",
    "may_have_happened": false,
    "message": "It did not work"
  },
  {
    "code": "cancelled"
  },
  {
    "code": "timed-out",
    "may_have_happened": true
  },
  {
    "code": "network",
    "host": "www.ecb.europa.eu",
    "message": "It did not work",
    "sent": false
  },
  {
    "code": "not-approved",
    "reason": "other-call"
  },
  {
    "code": "storage",
    "reason": {
      "key": "refused",
      "why": "locked"
    }
  },
  {
    "code": "storage",
    "reason": {
      "found": 9,
      "known": 3,
      "why": "newer"
    }
  },
  {
    "code": "storage",
    "reason": {
      "why": "gone"
    }
  },
  {
    "code": "storage",
    "reason": {
      "why": "damaged"
    }
  },
  {
    "code": "storage",
    "reason": {
      "why": "outdated"
    }
  },
  {
    "code": "storage",
    "reason": {
      "why": "disk-full"
    }
  },
  {
    "code": "storage",
    "reason": {
      "message": "It did not work",
      "why": "failed"
    }
  },
  {
    "code": "bad-message",
    "message": "It did not work"
  },
  {
    "code": "too-large",
    "limit": 100
  },
  {
    "code": "wrong-version",
    "ours": 1,
    "theirs": 2
  }
];

export const viewChangeSamples: sneck.ViewChange[] = [
  {
    "change": "put",
    "node": {
      "children": [
        101
      ],
      "id": 1,
      "kind": "list",
      "on_more": null,
      "on_select": "h1",
      "search": {
        "filter": "owner",
        "hint": "Find a color",
        "on_change": "h1",
        "text": null,
        "wait_for_pause": true
      },
      "selected": "red",
      "shows_detail": true,
      "title": "Colors"
    }
  },
  {
    "change": "children",
    "children": [
      1
    ],
    "id": 1
  },
  {
    "change": "roots",
    "ids": [
      1
    ]
  },
  {
    "change": "focus",
    "id": 1
  },
  {
    "change": "reset",
    "id": 1
  },
  {
    "change": "state",
    "state": {
      "state": "loading"
    }
  },
  {
    "alert": {
      "can_remember": false,
      "no": "Cancel",
      "no_is_danger": false,
      "on_answer": "h1",
      "picture": {
        "dark_source": null,
        "fallback": null,
        "shape": "plain",
        "source": {
          "from": "icon",
          "name": "coins"
        },
        "tint": null
      },
      "text": null,
      "title": "Remove this color?",
      "yes": "Remove",
      "yes_is_danger": true
    },
    "change": "alert"
  },
  {
    "alert": null,
    "change": "alert"
  }
];
