// @ts-nocheck
// Made by tools/demo-hook-sync.mjs from OpenStage Studio's demo-hook/protocol.ts (Studio commit e4cfe7a). Do not edit: change
// Studio's file and run the script again. Apache-2.0, the same owner as this program (see NOTICE).
// The demo-mode hook's protocol: the messages between a program and OpenStage Studio's player.
// This file has no DOM and no Node code, so both sides and the tests share it.

/** The global a program's shell sets (only when launched with the demo flag) to switch the hook on. */
export const SETTINGS_GLOBAL = "__OPENSTAGE_DEMO_HOOK__";

                               
                                                                                        
                   
                                                                                          
                
                                                                                                                            
                     
 

                     
                    
                   
                                                                                                            
                                                                               
                                       
                                                                                                                    
                                                                                                                             
                                                     
                                                                            
                                
                                              
                                                                 
                                                                   
                                                                                                                                  
                                                                                                                                    
                                                                                                                       
                                                  
                                     
                    
                     
                   
                                                                                                                                  
                                                                                                                                     
                                                                                                                                    
                                                                                                                             
                                         
                                                                                  

/** A command as sent, with the number its reply carries. */
                                                 

                        
              
              
                   
                 
 

/** A control as the hook reports it. The rectangle is in CSS pixels of the page; `viewport` says how big the page is. */
                              
             
                
               
                                         
                   
                   
                                                                                                                 
                 
                                                                                                                       
                      
                                                             
                    
                                                                                                                         
                    
                                                                                                                                       
                                                                                                                                   
                                                 
 

                        
                  
                      
                             
                           
                   
 

/** A piece of text on screen, as the `text` command reports it (for the frame scan). The rectangle is in CSS pixels. */
                               
               
                                         
 

/** Version 2 added the `text` command. Version 3 added a box's words, whether it takes several lines and whether it
 * has the focus to each control's report, and made Ctrl+A select a box's words. Version 4 reaches the program's own
 * frames (the same origin, such as a tools pane): their named controls are found, pressed and reported, and their text
 * read, with every place given on the program's page. No command changed. Version 5 clicks on words inside a control
 * (`click` and `position` with `words`), and Backspace and Delete remove text in an editable area. Version 6 sends the
 * focus and blur events a window that is not the active one does not get, so a program knows what has the focus, and a click's
 * events carry the point they land on and the mouse as the pointer, as a real click's do. No command changed. Version 7 makes
 * Space tick a tick box or choose a radio button and Enter in a form's box send the form, as they do for a person, reports
 * radio buttons and sliders by their own roles, and says whether a tick box is ticked. No command changed. Version 8 moves the cursor in an editable area with the arrow keys,
 * Home and End, and selects with Shift, as they do for a person. No command changed. Version 9 says in the answer to `position` which
 * part of the control shows, so a script whose pointer would go to a control hidden in a scrolling box is found. Version 10 adds
 * `reveal`, which scrolls a control below or above what shows into view before the step reaches for it or draws a box round it
 * (OpenStage Assess, 2026-11-26: the Answer sheets screen's Make a test was filled in out of sight below the fold). Version 11 adds
 * `outsideClick`, for steps in another program's window, and makes `settle` and `text` work while the program's own window is hidden
 * (OpenStage Capture hides itself while it captures): `settle` does not wait for the page to draw, which a hidden page never does, and
 * `text` reports nothing, since nothing of the page shows (OpenStage Capture, 2026-11-26). It also adds a rule it never rewrites that
 * keeps the browser's own focus ring off any control the hook has not marked, so the ring no longer depends on which window is in front. */
export const HOOK_VERSION = 11;

/** Where some words are in a control's text: the first place they appear as written, else the first ignoring case.
 * Null when they are not there. */
export function findWords(text        , words        )                          {
  if (!words) return null;
  let at = text.indexOf(words);
  if (at < 0) at = text.toLowerCase().indexOf(words.toLowerCase());
  return at < 0 ? null : [at, at + words.length];
}

/** Whether an endpoint is on this computer only. The hook never talks to anything else. */
export function isLoopback(endpoint        )          {
  try {
    const u = new URL(endpoint);
    return (u.protocol === "http:" || u.protocol === "ws:") && ["127.0.0.1", "[::1]", "localhost"].includes(u.hostname);
  } catch {
    return false;
  }
}

/** The hook's settings, if the program was launched in demo mode: from the global its shell set, and nowhere else (a page's
 * address can come from a link). Null means demo mode is off, which is the default. */
export function readSettings(global                         )                      {
  const fromGlobal = global[SETTINGS_GLOBAL]                                     ;
  const endpoint = fromGlobal?.endpoint ?? "";
  const token = fromGlobal?.token ?? "";
  const workspace = fromGlobal?.workspace;
  if (!endpoint || !token) return null;
  if (!isLoopback(endpoint)) return null;
  if (!/^[A-Za-z0-9_-]{16,128}$/.test(token)) return null;
  return { endpoint: endpoint.replace(/\/+$/, ""), token, ...(typeof workspace === "string" && workspace ? { workspace } : {}) };
}

/** What an arrow key, Home or End does to the cursor in an editable area when nothing handled the key: the browser does it only for a
 * real key, never for one a script sends, so the hook does it with Selection.modify. Shift extends the selection instead of moving the
 * cursor, Ctrl moves a word at a time (Left and Right) or a paragraph (Up and Down), and Home and End go to the start or end of the line.
 * Null for any other key, or with Alt (2026-11-23: PrismQDA's reader is selected with Shift and the arrow keys). */
export function caretMove(key        , modifiers          )                                                                                                                                                    {
  if (modifiers.includes("Alt") || modifiers.includes("Meta")) return null;
  const alter = modifiers.includes("Shift") ? "extend" : "move";
  const ctrl = modifiers.includes("Ctrl");
  switch (key) {
    case "ArrowLeft":
    case "ArrowRight":
      return { alter, direction: key === "ArrowRight" ? "forward" : "backward", granularity: ctrl ? "word" : "character" };
    case "ArrowUp":
    case "ArrowDown":
      return { alter, direction: key === "ArrowDown" ? "forward" : "backward", granularity: ctrl ? "paragraph" : "line" };
    case "Home":
    case "End":
      return ctrl ? null : { alter, direction: key === "End" ? "forward" : "backward", granularity: "lineboundary" };
    default:
      return null;
  }
}

/** Where a control shows. A tick box or a choice whose own input is hidden (drawn as a mark beside its words, as React Aria and many
 * others draw them) is a dot of a pixel or two, often far from what is drawn; a person clicks its label, so the label's place is
 * given, and the pointer goes there (2026-11-23: PrismQDA's tick boxes of a photograph's facts were reported 1,000 pixels below). */
export function shownRect(own                                  , label                                         )                                   {
  const hidden = own[2] <= 2 || own[3] <= 2;
  return hidden && label && label[2] > 2 && label[3] > 2 ? label : own;
}

/** Scale a control's CSS rectangle to pixels of a captured frame of `frame` size. */
export function toFrame(rect                                  , viewport                  , frame                  )                                   {
  const sx = frame[0] / viewport[0];
  const sy = frame[1] / viewport[1];
  return [Math.round(rect[0] * sx), Math.round(rect[1] * sy), Math.round(rect[2] * sx), Math.round(rect[3] * sy)];
}

/** In demo mode the page's look must not depend on whether its window is in front or where the real mouse rests, so the
 * hook rewrites the page's own style rules: focus and hover follow markers the hook sets, not the browser's state. */
const STATE_PSEUDOS                     = [
  [/:focus-visible(?![\w-])/g, "[data-demo-focus-visible]"],
  [/:focus-within(?![\w-])/g, "[data-demo-focus-within]"],
  [/:focus(?![\w-])/g, "[data-demo-focus]"],
  [/:hover(?![\w-])/g, "[data-demo-hover]"],
];

export function steadySelector(selector        )         {
  return STATE_PSEUDOS.reduce((sel, [re, attr]) => sel.replace(re, attr), selector);
}
