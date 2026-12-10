public class BuilderMutationProbe {
    private static final String VALUE = "A\ud83d\ude00B";

    public static void main(String[] args) {
        for (int index : new int[] {-1, 0, 1, 2, 3, 4, Integer.MAX_VALUE}) {
            StringBuilder builder = new StringBuilder(VALUE);
            StringBuffer buffer = new StringBuffer(VALUE);
            System.out.print("builder/delete/" + index + " ");
            try {
                System.out.print(builder == builder.deleteCharAt(index));
            } catch (StringIndexOutOfBoundsException exception) {
                report(exception);
            }
            print(builder, builder.capacity());
            System.out.print("buffer/delete/" + index + " ");
            try {
                System.out.print(buffer == buffer.deleteCharAt(index));
            } catch (StringIndexOutOfBoundsException exception) {
                report(exception);
            }
            print(buffer, buffer.capacity());
        }
        for (int index : new int[] {-1, 0, 1, 3, 4, 5, Integer.MAX_VALUE}) {
            for (String part : new String[] {null, "", "xy\u0100\ud83d\ude00"}) {
                StringBuilder builder = new StringBuilder(4).append(VALUE);
                StringBuffer buffer = new StringBuffer(4).append(VALUE);
                int partLength = part == null ? -1 : part.length();
                System.out.print("builder/insert/" + index + "/" + partLength + " ");
                try {
                    System.out.print(builder == builder.insert(index, part));
                } catch (StringIndexOutOfBoundsException exception) {
                    report(exception);
                }
                print(builder, builder.capacity());
                System.out.print("buffer/insert/" + index + "/" + partLength + " ");
                try {
                    System.out.print(buffer == buffer.insert(index, part));
                } catch (StringIndexOutOfBoundsException exception) {
                    report(exception);
                }
                print(buffer, buffer.capacity());
            }
        }
        StringBuffer buffer = new StringBuffer("a\u0100b");
        String snapshot = buffer.toString();
        buffer.deleteCharAt(1).insert(1, "c").append('!');
        System.out.println(snapshot + " " + buffer);

        StringBuilder builder = new StringBuilder("abcd");
        StringBuilder bytes = new StringBuilder("abcd");
        StringBuffer text = new StringBuffer("abcd");
        String oldText = text.toString();
        for (int index : new int[] {-1, 0, 1, 2, 3, 4, Integer.MAX_VALUE}) {
            char value = index == 0 ? '\u00ff' : index == 1 ? '\u0100' : '\ud83d';
            System.out.print("builder/set/" + index + " ");
            try {
                builder.setCharAt(index, value);
            } catch (StringIndexOutOfBoundsException exception) {
                report(exception);
            }
            print(builder, builder.capacity());
            System.out.print("buffer/set/" + index + " ");
            try {
                text.setCharAt(index, value);
            } catch (StringIndexOutOfBoundsException exception) {
                report(exception);
            }
            print(text, text.capacity());
        }
        bytes.setCharAt(0, '\u0100');
        bytes.setCharAt(0, 'a');
        bytes.setLength(0);
        print(bytes.append((CharSequence) "01234567", 0, 8), bytes.capacity());
        System.out.println(oldText + ":" + (builder.length() == oldText.length()));
        try {
            builder.charAt(4);
        } catch (StringIndexOutOfBoundsException exception) {
            report(exception);
            System.out.println();
        }
        for (int index : new int[] {-1, 0, 2, 4, 5, Integer.MAX_VALUE}) {
            StringBuilder building = new StringBuilder(4).append("abcd");
            StringBuffer buffering = new StringBuffer(4).append("abcd");
            System.out.print("builder/insert-char/" + index + " ");
            try {
                System.out.print(building == building.insert(index, '\u0100'));
            } catch (IndexOutOfBoundsException exception) {
                report(exception);
            }
            print(building, building.capacity());
            System.out.print("buffer/insert-char/" + index + " ");
            try {
                System.out.print(buffering == buffering.insert(index, '\ud83d'));
            } catch (IndexOutOfBoundsException exception) {
                report(exception);
            }
            print(buffering, buffering.capacity());
        }
    }

    private static void report(RuntimeException exception) {
        System.out.print(exception.getClass().getSimpleName() + ":" + exception.getMessage());
    }

    private static void print(CharSequence value, int capacity) {
        System.out.print(" #" + capacity);
        for (int i = 0; i < value.length(); i++) {
            System.out.print(" " + Integer.toHexString(value.charAt(i)));
        }
        System.out.println();
    }
}
