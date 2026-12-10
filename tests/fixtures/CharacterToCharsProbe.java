public class CharacterToCharsProbe {
    public static void main(String[] args) {
        for (int point : new int[] {0, 0xffff, 0xdfff, 0x10000, 0x1f600, 0x10ffff, -1, 0x110000}) {
            System.out.print(Integer.toHexString(point));
            try {
                print(Character.toChars(point));
            } catch (IllegalArgumentException exception) {
                System.out.println(failure(exception));
            }
        }
        System.out.println("fresh=" + (Character.toChars('a') != Character.toChars('a')));

        for (int point : new int[] {'A', 0x1f600, -1}) {
            for (int index : new int[] {-2, -1, 0, 1, 2, 3, Integer.MAX_VALUE}) {
                char[] destination = {'x', 'y', 'z'};
                System.out.print(Integer.toHexString(point) + "/" + index);
                try {
                    System.out.print("=" + Character.toChars(point, destination, index));
                } catch (RuntimeException exception) {
                    System.out.print(failure(exception));
                }
                print(destination);
            }
            try {
                Character.toChars(point, null, 3);
            } catch (RuntimeException exception) {
                System.out.println(Integer.toHexString(point) + "/null" + failure(exception));
            }
        }
    }

    private static String failure(RuntimeException exception) {
        return " -> " + exception.getClass().getSimpleName() + ":" + exception.getMessage();
    }

    private static void print(char[] units) {
        for (char unit : units) {
            System.out.print(" " + Integer.toHexString(unit));
        }
        System.out.println();
    }
}
