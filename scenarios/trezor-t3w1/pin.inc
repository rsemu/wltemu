# Type $PIN on the PIN keypad, whose digits are shuffled each time: each
# digit read off the screen and its key tapped (the keys at x 67, 190, 312
# and y 148, 250, 352, the tenth at 190, 453).
repeat  4
  char    D "$PIN" $N
  tap-match $D region 12 103 110 90 region 135 103 110 90 region 257 103 110 90 region 12 205 110 90 region 135 205 110 90 region 257 205 110 90 region 12 307 110 90 region 135 307 110 90 region 257 307 110 90 region 135 408 110 90
  run     300ms
end
