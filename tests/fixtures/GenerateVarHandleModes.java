import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.StringJoiner;

// javac must see the concrete field type at every signature-polymorphic call.
public class GenerateVarHandleModes {
    public static void main(String[] args) throws Exception {
        StringBuilder out = new StringBuilder("""
                import java.lang.invoke.MethodHandles;
                import java.lang.invoke.VarHandle;
                public class VarHandleModeInitializationProbe {
                    static int fail() { throw new IllegalStateException(); }
                    public static void main(String[] args) throws Exception {
                """);
        StringBuilder tests = new StringBuilder();
        for (Class<?> type : new Class<?>[] {boolean.class, byte.class, char.class, short.class,
                int.class, long.class, float.class, double.class, String.class}) {
            String name = type.getSimpleName();
            String owner = "Broken" + name;
            out.append("test").append(name).append("();\n");
            tests.append("static class ").append(owner).append(" { static int id = fail(); static ")
                 .append(name).append(" value; }\nstatic void test").append(name).append("() throws Exception {\n")
                 .append("VarHandle h = MethodHandles.lookup().findStaticVarHandle(").append(owner)
                 .append(".class, \"value\", ").append(name).append(".class);\n");
            VarHandle example = MethodHandles.arrayElementVarHandle(type.arrayType());
            for (VarHandle.AccessMode mode : VarHandle.AccessMode.values()) {
                MethodType signature = example.accessModeType(mode).dropParameterTypes(0, 2);
                StringJoiner inputs = new StringJoiner(", ");
                for (int i = 0; i < signature.parameterCount(); i++) {
                    inputs.add(type == boolean.class ? "true" : type == String.class ? "\"s\"" : "(" + name + ")1");
                }
                tests.append("try { ");
                if (signature.returnType() != void.class) {
                    String result = signature.returnType().getSimpleName();
                    tests.append(result).append(" result = (").append(result).append(") ");
                }
                tests.append("h.").append(mode.methodName()).append("(").append(inputs).append(");")
                     .append(" throw new AssertionError(); }\n")
                     .append("catch (LinkageError | UnsupportedOperationException failure) { ")
                     .append("System.out.println(\"").append(name).append(".").append(mode.methodName())
                     .append(" \" + failure); for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame); }\n");
            }
            tests.append("}\n");
        }
        Files.writeString(Path.of(args[0]), out.append("}\n").append(tests).append("}\n"));
    }
}
