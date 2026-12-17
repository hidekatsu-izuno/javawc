@SuppressWarnings("deprecation")
public class CharacterTraversalProbe implements CharSequence {
    static final String TEXT = "a\ud83d\ude00\ud800b\udc00\ud83d\ude00z";

    public int length() { return TEXT.length(); }
    public char charAt(int i) { return TEXT.charAt(i); }
    public CharSequence subSequence(int i, int j) { return TEXT.substring(i, j); }
    public String toString() { throw new AssertionError("used toString instead of charAt"); }

    static void traverse(CharSequence text) {
        int n = text.length();
        int result = 0;
        for (int i = 0; i < n; i++) {
            result = 31 * result + Character.codePointAt(text, i);
            result = 31 * result + Character.codePointBefore(text, i + 1);
            for (int j = i; j <= n; j++) {
                result = 31 * result + Character.codePointCount(text, i, j);
            }
        }
        System.out.println(result);
        for (int i = 0; i <= 7; i++) {
            System.out.println(Character.offsetByCodePoints(text, 0, i));
            System.out.println(Character.offsetByCodePoints(text, n, -i));
        }
    }

    public static void main(String[] args) {
        traverse(TEXT);
        traverse(new StringBuilder(TEXT));
        traverse(new CharacterTraversalProbe());
        char[] a = TEXT.toCharArray();
        for (int i = 1; i <= a.length; i++) {
            System.out.println(Character.codePointBefore(a, i));
            System.out.println(Character.codePointBefore(a, i, i - 1));
        }
        for (int i = 0; i <= 5; i++) {
            System.out.println(Character.offsetByCodePoints(a, 2, 5, 2, i));
            System.out.println(Character.offsetByCodePoints(a, 2, 5, 7, -i));
        }
        try { Character.codePointBefore(a, 0); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("array"); }
        try { Character.codePointBefore(a, 2, 2); }
        catch (IndexOutOfBoundsException e) { System.out.println("start"); }
        try { Character.offsetByCodePoints(a, 2, 5, 2, 6); }
        catch (IndexOutOfBoundsException e) { System.out.println("end"); }
        try { Character.offsetByCodePoints(TEXT, 1, Integer.MIN_VALUE); }
        catch (IndexOutOfBoundsException e) { System.out.println("offset"); }
        try { Character.codePointCount(TEXT, 1, 0); }
        catch (IndexOutOfBoundsException e) { System.out.println("count"); }
        try { Character.codePointBefore((CharSequence) null, 1); }
        catch (NullPointerException e) { System.out.println("null"); }
        for (char ch : new char[]{' ', 9, 10, 11, 12, 13, '1', '_', '$', 'a', '語', '\u3000'}) {
            System.out.println((int) Character.reverseBytes(ch));
            System.out.println(Character.isSpace(ch));
            System.out.println(Character.isJavaLetter(ch));
            System.out.println(Character.isJavaLetterOrDigit(ch));
        }
        Character letter = Character.valueOf('a');
        System.out.println(letter.compareTo('z'));
        System.out.println(Character.compare('z', 'a'));
        System.out.println(letter.toString());
        System.out.println(letter.hashCode());
        ModernCharacterProbe.run();
    }
}
