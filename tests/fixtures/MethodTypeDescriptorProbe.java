import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.invoke.MethodType;

public class MethodTypeDescriptorProbe {
    private static int initialized;

    static class Reference {
        static { initialized++; }
    }

    public static void main(String[] args) throws Exception {
        String descriptor = "(I[[Ljava/lang/String;[J)Ljava/lang/Double;";
        MethodType type = MethodType.fromMethodDescriptorString(descriptor, null);
        System.out.println("descriptor " + type + " " + type.toMethodDescriptorString());
        System.out.println("canonical " + (type == MethodType.methodType(Double.class, int.class, String[][].class, long[].class))
                + " " + (MethodType.fromMethodDescriptorString("()V", null) == MethodType.methodType(void.class)));
        System.out.println("uninitialized " + (MethodType.fromMethodDescriptorString(
                "(LMethodTypeDescriptorProbe$Reference;)V", null).parameterType(0) == Reference.class)
                + " " + initialized);

        String[] malformed = {null, "", "(V)V", "()[V", "()VV", "(Ljava.lang.String;)V", "([)V", "(J", "(Q)V",
                "()", "(Lx)V", "()Lmissing", "([V)V", "(I)[", "())V", "()Q", "([[[Q)V", "(I)VX",
                "(Lmissing/Before;)Q", "(I)Lmissing/Return;", "(Ljava/lang/String;)V."};
        for (int i = 0; i < malformed.length; i++) {
            try {
                MethodType.fromMethodDescriptorString(malformed[i], null);
            } catch (RuntimeException expected) {
                System.out.println("invalid " + i + " " + expected.getClass().getSimpleName() + " " + expected.getMessage());
            }
        }
        try {
            MethodType.fromMethodDescriptorString("([[Lmissing/DescriptorClass;)V", null);
        } catch (TypeNotPresentException expected) {
            System.out.println("missing " + expected.typeName() + " " + (expected.getCause() instanceof ClassNotFoundException)
                    + " " + expected.getMessage());
        }
        StringBuilder overflow = new StringBuilder("(");
        for (int i = 0; i < 128; i++) overflow.append('J');
        try {
            MethodType.fromMethodDescriptorString(overflow.append(")V").toString(), null);
        } catch (IllegalArgumentException expected) {
            System.out.println("slot overflow " + expected.getMessage());
        }
        for (String tag : new String[]{"D", "I", "["}) {
            StringBuilder descriptorLimit = new StringBuilder("(");
            for (int i = 0; i < 260; i++) descriptorLimit.append(tag);
            descriptorLimit.append("I)V");
            try {
                MethodType.fromMethodDescriptorString(descriptorLimit.toString(), null);
            } catch (IllegalArgumentException expected) {
                System.out.println("limit " + tag + " " + expected.getMessage());
            }
        }

        // Package the payload as a .bin resource to retain its original classfile.
        InputStream input = MethodTypeDescriptorProbe.class.getResourceAsStream("/MethodTypeDescriptorPayload.bin");
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[1024];
        for (int n = input.read(buffer); n >= 0; n = input.read(buffer)) output.write(buffer, 0, n);
        input.close();
        byte[] bytes = output.toByteArray();
        MethodTypeDescriptorLoader first = new MethodTypeDescriptorLoader();
        MethodTypeDescriptorLoader second = new MethodTypeDescriptorLoader();
        Class<?> firstClass = first.loadPayload(bytes);
        Class<?> secondClass = second.loadPayload(bytes);
        String loadedDescriptor = "(LMethodTypeDescriptorPayload;)[LMethodTypeDescriptorPayload;";
        MethodType a = MethodType.fromMethodDescriptorString(loadedDescriptor, first);
        MethodType b = MethodType.fromMethodDescriptorString(loadedDescriptor, second);
        System.out.println("loaders " + (a.parameterType(0) == firstClass) + " " + (b.parameterType(0) == secondClass)
                + " " + (a.returnType().getComponentType() == firstClass) + " " + !a.equals(b)
                + " " + (a == MethodType.methodType(a.returnType(), firstClass)));
    }
}

class MethodTypeDescriptorLoader extends ClassLoader {
    Class<?> loadPayload(byte[] bytes) {
        return defineClass("MethodTypeDescriptorPayload", bytes, 0, bytes.length);
    }
}

class MethodTypeDescriptorPayload {}
