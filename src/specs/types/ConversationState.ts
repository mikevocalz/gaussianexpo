/**
 * What the persona is doing in a conversation, which shapes its idle motion. `speaking` narrows
 * saccades, calms head drift and allows beat gestures; `thinking` turns the gaze slightly away;
 * `listening` keeps gaze breaks and blinks at their resting rate.
 * @see {@linkcode DriverInput.conversation}
 */
export type ConversationState = 'listening' | 'speaking' | 'thinking';
