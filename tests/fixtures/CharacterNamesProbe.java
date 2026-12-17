public class CharacterNamesProbe {
    public static void main(String[] args) {
        for (int cp : new int[]{0, 9, 10, 32, 'A', 0xe9, 0x301, 0x378, 0x3a3, 0x3042,
                0x4e00, 0xac00, 0xd800, 0xe000, 0x10400, 0x1f600, 0x10ffff}) {
            String name = Character.getName(cp);
            System.out.println(name);
            if (name != null) NameRoundTrip.check(cp, name);
        }
        for (int bad : new int[]{-1, 0x110000}) {
            try { Character.getName(bad); } catch (IllegalArgumentException expected) {
                System.out.println("range");
            }
        }
        NameRoundTrip.invalid();
    }
}
