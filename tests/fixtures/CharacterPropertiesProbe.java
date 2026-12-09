public class CharacterPropertiesProbe {
    public static void main(String[] args) {
        int[] points = {-1, 'A', '5', 'Ⅼ', '½', '²', '９', 'Ｆ', '٥', '४', '界', 0xa0, 0x2003, 0x200d,
                '\n', '(', '_', '$', 0xd800, 0x1d7d0, 0x11f50, 0x1ccf0, 0x10ffff, 0x110000};
        for (int p : points) {
            System.out.println(p + " " + Character.isDigit(p) + " " + Character.isDefined(p) + " "
                    + Character.isLetter(p) + " " + Character.isLetterOrDigit(p) + " " + Character.isAlphabetic(p) + " "
                    + Character.isIdeographic(p) + " " + Character.isSpaceChar(p) + " " + Character.isWhitespace(p) + " "
                    + Character.isISOControl(p) + " " + Character.isIdentifierIgnorable(p) + " "
                    + Character.isUnicodeIdentifierStart(p) + " " + Character.isUnicodeIdentifierPart(p) + " "
                    + Character.isJavaIdentifierStart(p) + " " + Character.isJavaIdentifierPart(p) + " "
                    + Character.isMirrored(p) + " " + Character.getType(p) + " " + Character.getDirectionality(p) + " "
                    + Character.getNumericValue(p) + " " + Character.digit(p, 10) + " " + Character.digit(p, 36));
        }
        char fullwidth = 'Ａ';
        System.out.println(Character.isDigit('７'));
        System.out.println(Character.isWhitespace('\t'));
        System.out.println(Character.digit(fullwidth, 16));
        System.out.println(Character.digit(fullwidth, 1));
        System.out.println(Character.digit(fullwidth, 37));
        System.out.println(Character.forDigit(15, 16));
        System.out.println((int) Character.forDigit(16, 16));
    }
}
