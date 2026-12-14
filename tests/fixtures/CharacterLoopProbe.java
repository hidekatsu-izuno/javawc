public class CharacterLoopProbe {
    static int scan(int from) {
        int hash = 1;
        for (int i = 0; i < 65536; i++) {
            int p = i + from;
            hash = hash * 31 + Character.getType(p);
            hash = hash * 31 + Character.getNumericValue(p);
            hash = hash * 31 + Character.getDirectionality(p);
            hash = hash * 31 + Boolean.compare(Character.isLetter(p), false);
            hash = hash * 31 + Boolean.compare(Character.isWhitespace(p), false);
        }
        return hash;
    }

    public static void main(String[] args) {
        // Include invalid code points on both sides, and every UTF-16 surrogate.
        System.out.println(scan(-32768));
        for (int plane = 0; plane <= 17; plane++) {
            System.out.println(scan(plane << 16));
        }
    }
}
