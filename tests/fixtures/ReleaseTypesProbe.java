// Compile using a newer API with a Java 8 classfile target. A deployed
// dependency can have a supported classfile version but require newer types.
public class ReleaseTypesProbe {
    static class Checksum {
        public java.util.zip.CRC32C value() { return null; }
        public static void main(String[] args) { System.out.println("checksum"); }
    }
    static class Hex {
        public void consume(java.util.HexFormat value) {}
        public static void main(String[] args) { System.out.println("hex"); }
    }
    static class Sequenced {
        public java.util.SequencedCollection<?>[][] items() { return null; }
        public static void main(String[] args) { System.out.println("sequenced"); }
    }
    static class ClassApi {
        public java.lang.classfile.ClassFile api() { return null; }
        public static void main(String[] args) { System.out.println("classfile"); }
    }
    abstract static class ImplementsNewApi implements java.util.SequencedCollection<String> {
        public static void main(String[] args) { System.out.println("hierarchy"); }
    }
    static class Fields {
        public java.util.HexFormat field;
    }
    static class Constructors {
        Constructors(java.util.SequencedCollection<?> value) {}
    }
    static void report(NoClassDefFoundError failure) {
        System.out.println(failure.getMessage());
        System.out.println(failure.getCause().getClass().getName());
        System.out.println(failure.getCause().getMessage());
    }
    public static void main(String[] args) {
        try {
            System.out.println(" ".isBlank());
        } catch (NoSuchMethodError failure) {
            System.out.println(failure);
        }
        try {
            System.out.println("hi".stripIndent());
        } catch (NoSuchMethodError failure) {
            System.out.println(failure);
        }
        try {
            System.out.println(java.util.List.of().size());
        } catch (NoSuchMethodError failure) {
            System.out.println(failure);
        }
        try {
            java.util.List<String> values = new java.util.ArrayList<>();
            values.add("first");
            System.out.println(values.getFirst());
        } catch (NoSuchMethodError failure) {
            System.out.println(failure);
        }
        try {
            System.out.println(new java.util.zip.CRC32C().getValue());
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(java.lang.classfile.ClassFile.of() != null);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(Checksum.class.getDeclaredMethods().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(Hex.class.getDeclaredMethods().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(Sequenced.class.getDeclaredMethods().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(ClassApi.class.getDeclaredMethods().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(Fields.class.getDeclaredFields().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(Constructors.class.getDeclaredConstructors().length);
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
        try {
            System.out.println(java.util.HexFormat.class.getName());
        } catch (NoClassDefFoundError failure) {
            report(failure);
        }
    }
}
