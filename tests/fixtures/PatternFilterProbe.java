import java.io.*;

public class PatternFilterProbe implements ObjectInputFilter.FilterInfo {
    private Class<?> type;
    public Class<?> serialClass() { return type; }
    public long arrayLength() { return type != null && type.isArray() ? 3 : -1; }
    public long depth() { return 2; }
    public long references() { return 4; }
    public long streamBytes() { return 20; }

    public static void main(String[] args) throws Exception {
        PatternFilterProbe info = new PatternFilterProbe();
        for (String p : new String[] {"", ";;", "!", "!.*", "a/", "/a", "bogus=1",
                "maxdepth=-1", "maxdepth=-002", "maxrefs=１２", "maxbytes=9223372036854775807",
                "maxdepth=3;.*", "maxdepth=9223372036854775808", "maxbytes=no", "maxrefs=4;maxbytes=20;maxdepth=2;maxarray=3",
                "maxrefs=3", "maxbytes=19", "maxarray=2;*", "maxdepth=1;maxdepth=2",
                "!java.lang.String;*", "java.base/java.lang.*;!*", "!java.**;Pattern*",
                "java.lang.*;!*", "java.util.**", "foo/*;!java.base/java.lang.Str*",
                "!*", "java.lang.String;!*", "maxdepth=1;java.lang.String"}) {
            try {
                ObjectInputFilter filter = ObjectInputFilter.Config.createFilter(p);
                System.out.print(filter == null ? "empty" : filter.toString());
                if (filter != null) {
                    for (Class<?> c : new Class<?>[] {null, int.class, int[][].class,
                            String.class, String[][].class, java.util.ArrayList.class,
                            java.util.concurrent.Future.class, PatternFilterProbe.class}) {
                        info.type = c;
                        System.out.print(" " + filter.checkInput(info));
                    }
                }
                System.out.println();
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getClass().getName() + " " + ex.getMessage());
            }
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new byte[5]);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            in.setObjectInputFilter(ObjectInputFilter.Config.createFilter("maxarray=4;*"));
            in.readObject();
            throw new AssertionError();
        } catch (InvalidClassException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
