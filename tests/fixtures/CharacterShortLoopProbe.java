public class CharacterShortLoopProbe {
    public static void main(String[] args) {
        int hash = Character.getType(args.length);
        for (int i = 0; i < 65535; i++) {
            hash = hash * 31 + Character.getType(i);
        }
        for (int i = 0; i < 100000; i++) {
            if (i == 12) break;
            hash += Character.getNumericValue(i);
        }
        System.out.println(hash);
    }
}
