import java.lang.classfile.AccessFlags;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.FieldModel;
import java.lang.classfile.MethodModel;
import java.lang.classfile.constantpool.ClassEntry;
import java.lang.classfile.constantpool.Utf8Entry;
import java.lang.reflect.AccessFlag;
import java.util.Arrays;

public final class ClassFileApiProbe implements Runnable, AutoCloseable {
    private static final long serial = 4;
    public volatile String label;
    protected double valeur;

    public static void main(String[] args) throws Exception {
        ClassFile context = ClassFile.of();
        System.out.println(ClassFile.class.isInterface() + "/" + (context == ClassFile.of()) + "/"
            + context.getClass().getName() + "/" + ClassFile.latestMajorVersion() + "/"
            + ClassFile.latestMinorVersion());
        byte[] ownClass = ClassFileApiProbe.class.getResourceAsStream("ClassFileApiProbe.class").readAllBytes();
        ClassModel model = context.parse(ownClass);
        System.out.println(model.getClass().getName() + "/" + model.majorVersion() + "/"
            + model.minorVersion() + "/" + model.isModuleInfo());
        System.out.println(model.thisClass().asInternalName() + "/"
            + model.thisClass().getClass().getName() + "/" + (model.thisClass() == model.thisClass()));
        System.out.println(model.superclass().orElseThrow().asInternalName() + "/"
            + (model.superclass() == model.superclass()));
        for (ClassEntry type : model.interfaces()) {
            System.out.println("interface " + type.name().stringValue());
        }
        AccessFlags flags = model.flags();
        showFlags(flags);
        System.out.println("has " + flags.has(AccessFlag.SUPER) + "/" + flags.has(AccessFlag.SYNCHRONIZED)
            + "/" + (flags == model.flags()) + "/" + (flags.flags() == flags.flags()));
        for (FieldModel field : model.fields()) {
            System.out.println("field " + field.fieldName().stringValue() + "/" + field.fieldType().stringValue()
                + "/" + (field.parent().orElseThrow() == model));
            showFlags(field.flags());
        }
        for (MethodModel method : model.methods()) {
            System.out.println("method " + method.methodName().stringValue() + "/" + method.methodType().stringValue()
                + "/" + (method.parent().orElseThrow() == model));
            showFlags(method.flags());
        }
        System.out.println("lists " + (model.fields() == model.fields()) + "/" + (model.methods() == model.methods())
            + "/" + (model.interfaces() == model.interfaces()));
        Utf8Entry utf8 = model.thisClass().name();
        System.out.println("name " + utf8.getClass().getName() + "/" + utf8.length() + "/"
            + utf8.charAt(0) + "/" + utf8.subSequence(0, 5) + "/"
            + utf8.equalsString("ClassFileApiProbe"));
        try {
            utf8.equalsString(null);
        } catch (NullPointerException error) {
            System.out.println("null name/" + error.getMessage());
        }
        checkError("null", context, null);
        checkError("empty", context, new byte[0]);
        checkError("short", context, Arrays.copyOf(ownClass, 8));
        checkError("truncated", context, Arrays.copyOf(ownClass, 10));
        byte[] wrongMagic = ownClass.clone();
        wrongMagic[0] = 0;
        checkError("magic", context, wrongMagic);
        byte[] future = ownClass.clone();
        future[7] = 70;
        checkError("future", context, future);
        byte[] preview = Arrays.copyOf(ownClass, ownClass.length + 3);
        preview[4] = (byte) 255;
        preview[5] = (byte) 255;
        System.out.println("preview " + context.parse(preview).minorVersion());
    }

    private static void showFlags(AccessFlags flags) {
        System.out.println(flags.location() + "/" + flags.flagsMask() + "/" + flags.flags());
    }

    private static void checkError(String label, ClassFile context, byte[] bytes) {
        try {
            context.parse(bytes);
            System.out.println(label + "/accepted");
        } catch (IllegalArgumentException | NullPointerException error) {
            System.out.println(label + "/" + error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }

    public synchronized void run() { }

    public void close() { }

    public native int nativeMethod(int value);
}
