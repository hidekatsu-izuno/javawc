import java.lang.classfile.AttributeMapper;
import java.lang.classfile.ClassFile;
import java.lang.classfile.TypeAnnotation;

public class ClassFileEnumsProbe {
    public static void main(String[] args) {
        checkEnum(AttributeMapper.AttributeStability.values(), AttributeMapper.AttributeStability.class);
        checkEnum(ClassFile.AttributesProcessingOption.values(), ClassFile.AttributesProcessingOption.class);
        checkEnum(ClassFile.ConstantPoolSharingOption.values(), ClassFile.ConstantPoolSharingOption.class);
        checkEnum(ClassFile.DeadCodeOption.values(), ClassFile.DeadCodeOption.class);
        checkEnum(ClassFile.DeadLabelsOption.values(), ClassFile.DeadLabelsOption.class);
        checkEnum(ClassFile.DebugElementsOption.values(), ClassFile.DebugElementsOption.class);
        checkEnum(ClassFile.LineNumbersOption.values(), ClassFile.LineNumbersOption.class);
        checkEnum(ClassFile.ShortJumpsOption.values(), ClassFile.ShortJumpsOption.class);
        checkEnum(ClassFile.StackMapsOption.values(), ClassFile.StackMapsOption.class);

        for (AttributeMapper.AttributeStability s : AttributeMapper.AttributeStability.values()) {
            System.out.println("stability " + s.ordinal() + " " + s.name() + " "
                + (AttributeMapper.AttributeStability.valueOf(s.name()) == s));
        }
        System.out.println("options "
            + (ClassFile.AttributesProcessingOption.valueOf("DROP_UNSTABLE_ATTRIBUTES") == ClassFile.AttributesProcessingOption.DROP_UNSTABLE_ATTRIBUTES) + " "
            + (ClassFile.ConstantPoolSharingOption.valueOf("NEW_POOL") == ClassFile.ConstantPoolSharingOption.NEW_POOL) + " "
            + (ClassFile.DeadCodeOption.valueOf("KEEP_DEAD_CODE") == ClassFile.DeadCodeOption.KEEP_DEAD_CODE) + " "
            + (ClassFile.DeadLabelsOption.valueOf("DROP_DEAD_LABELS") == ClassFile.DeadLabelsOption.DROP_DEAD_LABELS) + " "
            + (ClassFile.DebugElementsOption.valueOf("DROP_DEBUG") == ClassFile.DebugElementsOption.DROP_DEBUG) + " "
            + (ClassFile.LineNumbersOption.valueOf("DROP_LINE_NUMBERS") == ClassFile.LineNumbersOption.DROP_LINE_NUMBERS) + " "
            + (ClassFile.ShortJumpsOption.valueOf("FAIL_ON_SHORT_JUMPS") == ClassFile.ShortJumpsOption.FAIL_ON_SHORT_JUMPS) + " "
            + (ClassFile.StackMapsOption.valueOf("DROP_STACK_MAPS") == ClassFile.StackMapsOption.DROP_STACK_MAPS));

        for (TypeAnnotation.TargetType t : TypeAnnotation.TargetType.values()) {
            System.out.println("target " + t.ordinal() + " " + t.name() + " "
                + t.targetTypeValue() + " " + t.sizeIfFixed() + " "
                + (TypeAnnotation.TargetType.valueOf(t.name()) == t) + " "
                + (Enum.valueOf(TypeAnnotation.TargetType.class, t.name()) == t));
        }
        System.out.println("target-fields "
            + TypeAnnotation.TargetType.CLASS_TYPE_PARAMETER.targetTypeValue() + " "
            + TypeAnnotation.TargetType.FIELD.sizeIfFixed() + " "
            + TypeAnnotation.TargetType.LOCAL_VARIABLE.sizeIfFixed() + " "
            + TypeAnnotation.TargetType.CAST.sizeIfFixed());

        for (TypeAnnotation.TypePathComponent.Kind k : TypeAnnotation.TypePathComponent.Kind.values()) {
            System.out.println("path " + k.ordinal() + " " + k.name() + " " + k.tag() + " "
                + (TypeAnnotation.TypePathComponent.Kind.valueOf(k.name()) == k) + " "
                + (Enum.valueOf(TypeAnnotation.TypePathComponent.Kind.class, k.name()) == k));
        }
        System.out.println("path-field " + TypeAnnotation.TypePathComponent.Kind.TYPE_ARGUMENT.tag());

        checkInvalid(() -> AttributeMapper.AttributeStability.valueOf("MISSING"));
        checkInvalid(() -> AttributeMapper.AttributeStability.valueOf(null));
        checkInvalid(() -> ClassFile.StackMapsOption.valueOf("MISSING"));
        checkInvalid(() -> ClassFile.StackMapsOption.valueOf(null));
        checkInvalid(() -> TypeAnnotation.TargetType.valueOf("MISSING"));
        checkInvalid(() -> TypeAnnotation.TargetType.valueOf(null));
        checkInvalid(() -> TypeAnnotation.TypePathComponent.Kind.valueOf("MISSING"));
        checkInvalid(() -> TypeAnnotation.TypePathComponent.Kind.valueOf(null));
    }

    private static <E extends Enum<E>> void checkEnum(E[] values, Class<E> type) {
        System.out.println(type.getName() + " " + values.length);
        for (int i = 0; i < values.length; i++) {
            E e = values[i];
            System.out.println(e.ordinal() + " " + e.name() + " "
                + (e.ordinal() == i) + " "
                + (Enum.valueOf(type, e.name()) == e) + " "
                + (e.getDeclaringClass() == type));
        }
        System.out.println("cmp " + values[0].compareTo(values[values.length - 1]));
    }

    private static void checkInvalid(Runnable action) {
        try {
            action.run();
            System.out.println("unexpected");
        } catch (IllegalArgumentException | NullPointerException e) {
            System.out.println(e.getClass().getSimpleName() + ": " + e.getMessage());
        }
    }
}
