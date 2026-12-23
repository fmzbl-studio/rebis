if exists("b:current_syntax")
  finish
endif

syntax match mosaicAtom /[^][(){}<>";`[:space:]]\+/
syntax match mosaicOperator /\[\]\|<\/>\|<->\|>-<\|->\|<-\|<>\|><\|?\~\|?#\|%?\|`\|\^/
syntax region mosaicGroup transparent matchgroup=mosaicParen start=/(/ end=/)/ contains=mosaicAtom,mosaicOperator,mosaicPrompt,mosaicComment,mosaicGroup,mosaicContext
syntax match mosaicParen /[][]\|[{}]/

" Angles delimit context only after ?<; quoted/commented angles remain data.
" Parenthesized selectors protect their own ordinary arrow punctuation.
syntax region mosaicContext transparent matchgroup=mosaicOperator start=/?</ end=/>/ contains=mosaicAtom,mosaicPrompt,mosaicComment,mosaicGroup,mosaicContextBranch
syntax region mosaicContextBranch contained transparent matchgroup=mosaicOperator start=/</ end=/>/ contains=mosaicAtom,mosaicPrompt,mosaicComment,mosaicGroup,mosaicContextBranch
syntax region mosaicPrompt start=/"/ skip=/\\./ end=/"/
syntax match mosaicComment /;.*/

highlight default link mosaicOperator Operator
highlight default link mosaicAtom Identifier
highlight default link mosaicParen Delimiter
highlight default link mosaicPrompt String
highlight default link mosaicComment Comment

let b:current_syntax = "mosaic"
