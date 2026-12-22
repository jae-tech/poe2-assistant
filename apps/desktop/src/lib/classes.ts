import classes from './classes.json';

/** Classes and ascendancies of patch 1.0, in the words of the Korean client.
 *  The app reads the same file to understand the game's log. */
export const ascendancies: Record<string, string[]> = classes;
