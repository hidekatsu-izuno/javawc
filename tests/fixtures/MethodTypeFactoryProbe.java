import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodType;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

import static java.lang.constant.ConstantDescs.*;

public class MethodTypeFactoryProbe {
    public static void main(String[] args) throws Exception {
        Class<?>[] parameters = {int.class};
        MethodType dynamicFirst = MethodType.methodType(String.class, parameters);
        parameters[0] = Object.class;
        System.out.println("factory first " + (dynamicFirst == MethodTypeFactoryValues.first())
                + " " + dynamicFirst + " " + dynamicFirst.toMethodDescriptorString());
        MethodType constantFirst = MethodTypeFactoryValues.second();
        System.out.println("constant first " + (constantFirst == MethodType.methodType(Number.class)));
        MethodType mixed = MethodType.methodType(Integer.class, Long.class, float.class, String[][].class);
        MethodType fromList = MethodType.methodType(Integer.class,
                Arrays.<Class<?>>asList(Long.class, float.class, String[][].class));
        System.out.println("creation " + (mixed == fromList) + " " + mixed.hasPrimitives() + " " + mixed.hasWrappers()
                + " " + mixed + " " + mixed.toMethodDescriptorString());
        System.out.println("from signature " + (MethodType.methodType(Integer.class, mixed) == mixed));
        System.out.println("Void wrapper " + MethodType.methodType(void.class, Void.class).hasWrappers()
                + " " + MethodType.methodType(Void.class).hasWrappers());

        MethodType edited = mixed.changeReturnType(void.class).changeParameterType(1, double.class)
                .insertParameterTypes(1, short.class).appendParameterTypes(Arrays.<Class<?>>asList(boolean.class));
        MethodType expected = MethodType.methodType(void.class, Long.class, short.class,
                double.class, String[][].class, boolean.class);
        System.out.println("edited " + (edited == expected) + " " + edited);
        System.out.println("drop " + (edited.dropParameterTypes(1, 4) == MethodType.methodType(void.class, Long.class, boolean.class)));
        System.out.println("no-op " + (mixed == mixed.changeReturnType(Integer.class))
                + " " + (mixed == mixed.changeParameterType(0, Long.class))
                + " " + (mixed == mixed.dropParameterTypes(2, 2)));
        MethodType inserted = mixed.insertParameterTypes(2, Arrays.<Class<?>>asList(byte.class, char.class))
                .appendParameterTypes(long.class);
        System.out.println("overloads " + inserted);
        MethodType generic = MethodType.genericMethodType(2, true);
        System.out.println("generic " + (generic == MethodType.methodType(Object.class, Object.class, Object.class, Object[].class))
                + " " + (MethodType.genericMethodType(2) == generic.dropParameterTypes(2, 3)));

        for (int i = 0; i < 11; i++) {
            try {
                switch (i) {
                    case 0: MethodType.methodType(null); break;
                    case 1: MethodType.methodType(void.class, (Class<?>[]) null); break;
                    case 2: MethodType.methodType(void.class, (Class<?>) null); break;
                    case 3: MethodType.methodType(String.class, void.class); break;
                    case 4: mixed.changeParameterType(-1, int.class); break;
                    case 5: mixed.insertParameterTypes(4, int.class); break;
                    case 6: mixed.dropParameterTypes(2, 1); break;
                    case 7: MethodType.genericMethodType(-1, false); break;
                    case 8: MethodType.genericMethodType(255, true); break;
                    case 9:
                        Class<?>[] wide = new Class<?>[128];
                        Arrays.fill(wide, long.class);
                        MethodType.methodType(void.class, wide);
                        break;
                    default: mixed.changeReturnType(null);
                }
            } catch (RuntimeException expectedFailure) {
                System.out.println("failure " + i + " " + expectedFailure.getClass().getSimpleName());
            }
        }

        for (int i = 0; i < 13; i++) {
            Class<?>[] params = new Class<?>[i == 3 || i >= 9 ? 260 : 160];
            Arrays.fill(params, double.class);
            try {
                switch (i) {
                    case 0: MethodType.genericMethodType(-1); break;
                    case 1: MethodType.genericMethodType(255, true); break;
                    case 2: MethodType.methodType(void.class, void.class); break;
                    case 3: MethodType.methodType(void.class, Arrays.asList(params)); break;
                    case 4: MethodType.methodType(void.class, params); break;
                    case 5:
                        params[159] = null;
                        MethodType.methodType(void.class, params);
                        break;
                    case 6:
                        params[159] = void.class;
                        MethodType.methodType(void.class, params);
                        break;
                    case 7: MethodType.methodType(void.class, int.class, params); break;
                    case 8: mixed.insertParameterTypes(1, params); break;
                    case 9: MethodType.methodType(void.class, params); break;
                    case 10: MethodType.methodType(void.class, int.class, params); break;
                    case 11: mixed.appendParameterTypes(params); break;
                    default:
                        params[259] = void.class;
                        mixed.appendParameterTypes(params);
                }
            } catch (IllegalArgumentException ex) {
                System.out.println("validation " + i + " " + ex.getMessage());
            } catch (NullPointerException ex) {
                System.out.println("null parameter " + i);
            }
        }

        Class<?>[] nearLimit = new Class<?>[128];
        Arrays.fill(nearLimit, long.class);
        nearLimit[127] = int.class;
        System.out.println("slot limit " + MethodType.methodType(void.class, nearLimit).parameterCount());

        MethodType base = MethodType.methodType(void.class);
        MethodType atLimit = base.insertParameterTypes(0, nearLimit);
        System.out.println("insert limit " + (atLimit == MethodType.methodType(void.class, nearLimit)));
        try {
            base.changeReturnType(int.class).appendParameterTypes(double.class).appendParameterTypes(nearLimit);
        } catch (IllegalArgumentException ex) {
            System.out.println("combined " + ex.getMessage());
        }

        InputStream input = MethodTypeFactoryProbe.class.getResourceAsStream("/MethodTypeLoaderPayload.bin");
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[1024];
        for (int n = input.read(buffer); n >= 0; n = input.read(buffer)) {
            output.write(buffer, 0, n);
        }
        input.close();
        byte[] bytes = output.toByteArray();
        Class<?> firstClass = new MethodTypeFactoryLoader().loadType(bytes);
        Class<?> secondClass = new MethodTypeFactoryLoader().loadType(bytes);
        MethodType firstLoader = MethodType.methodType(firstClass, firstClass);
        MethodType secondLoader = MethodType.methodType(secondClass, secondClass);
        System.out.println("loader identity " + (firstClass != secondClass) + " " + !firstLoader.equals(secondLoader)
                + " " + (firstLoader == MethodType.methodType(firstClass, firstClass))
                + " " + firstLoader.toMethodDescriptorString().equals(secondLoader.toMethodDescriptorString()));
    }
}

class MethodTypeFactoryLoader extends ClassLoader {
    Class<?> loadType(byte[] bytes) {
        return defineClass("MethodTypeLoaderPayload", bytes, 0, bytes.length);
    }
}

class MethodTypeLoaderPayload {}

// The generator overwrites this class after javac type-checks the probe.
class MethodTypeFactoryValues {
    static MethodType first() { throw new AssertionError(); }
    static MethodType second() { throw new AssertionError(); }
}

class WriteMethodTypeFactoryValues {
    public static void main(String[] args) throws Exception {
        byte[] bytes = ClassFile.of().build(ClassDesc.of("MethodTypeFactoryValues"), builder -> {
            builder.withVersion(52, 0);
            builder.withMethodBody("first", MethodTypeDesc.of(CD_MethodType), ClassFile.ACC_STATIC,
                    code -> code.ldc(MethodTypeDesc.of(CD_String, CD_int)).areturn());
            builder.withMethodBody("second", MethodTypeDesc.of(CD_MethodType), ClassFile.ACC_STATIC,
                    code -> code.ldc(MethodTypeDesc.of(CD_Number)).areturn());
        });
        Files.write(Path.of(args[0], "MethodTypeFactoryValues.class"), bytes);
    }
}
