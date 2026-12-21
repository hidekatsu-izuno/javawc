import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.util.Arrays;
import java.util.function.Function;

public class ClassReaderProbe {
    static class Sample {
        private final long value = 0x123456789abcdef0L;
    }

    public static void main(String[] args) throws Exception {
        for (Class<?> api : new Class<?>[]{ClassReader.class, BufWriter.class, AttributeMapper.class}) {
            System.out.println(api.getName() + " " + api.getDeclaredMethods().length);
        }
        byte[] data;
        try (var input = ClassReaderProbe.class.getResourceAsStream("/reader.bin")) {
            data = input.readAllBytes();
        }
        ClassModel model = ClassFile.of().parse(data);
        ClassReader reader = (ClassReader) model.constantPool();
        System.out.println(reader.getClass().getName());
        System.out.println(reader.classfileLength() == data.length);
        System.out.println(reader.flags() == model.flags().flagsMask());
        System.out.println(reader.thisClassEntry() == model.thisClass());
        System.out.println(reader.superclassEntry().get() == model.superclass().get());
        System.out.println(reader.customAttributes().apply(model.thisClass().name()) == null);
        Function<Utf8Entry, AttributeMapper<?>> mapper = name -> null;
        ClassModel custom = ClassFile.of(ClassFile.AttributeMapperOption.of(mapper)).parse(data);
        System.out.println(((ClassReader) custom.constantPool()).customAttributes() == mapper);
        System.out.println(reader.readU2(8) == reader.size());
        System.out.println(reader.readU2(6) == model.majorVersion());
        System.out.println(reader.readU1(0) + "/" + reader.readS1(0));
        System.out.println(reader.readU2(2) + "/" + reader.readS2(2));
        System.out.println(reader.readInt(0) + "/" + reader.readLong(1));
        System.out.println(Float.floatToRawIntBits(reader.readFloat(0)));
        System.out.println(Double.doubleToRawLongBits(reader.readDouble(1)));
        System.out.println(Arrays.toString(reader.readBytes(data.length - 2, 5)));
        byte[] copy = reader.readBytes(0, 8);
        copy[0] = 1;
        System.out.println(reader.readU1(0));
        System.out.println(reader.readEntryOrNull(4) == null);
        System.out.println(reader.readEntryOrNull(4, ClassEntry.class) == null);
        int index = model.thisClass().index();
        data[0] = (byte) (index >>> 8);
        data[1] = (byte) index;
        System.out.println(reader.readEntry(0) == reader.thisClassEntry());
        System.out.println(reader.readEntry(0, ClassEntry.class) == reader.thisClassEntry());
        System.out.println(reader.readEntryOrNull(0) == reader.thisClassEntry());
        System.out.println(reader.readEntryOrNull(0, ClassEntry.class) == reader.thisClassEntry());
        try {
            reader.readEntry(0, Utf8Entry.class);
        } catch (ConstantPoolException ex) {
            System.out.println("wrong type");
        }
        try {
            reader.readEntry(4);
        } catch (ConstantPoolException ex) {
            System.out.println("zero index");
        }
        for (int offset : new int[]{-1, data.length - 7, Integer.MAX_VALUE}) {
            try {
                reader.readLong(offset);
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage() + " " + ex.getCause().getClass().getName());
            }
        }
        try {
            reader.readBytes(-1, 3);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            reader.copyBytesTo(null, 0, 1);
        } catch (NullPointerException ex) {
            System.out.println("null writer");
        }
    }
}
