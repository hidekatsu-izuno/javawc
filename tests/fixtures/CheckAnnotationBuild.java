import java.util.Arrays;

public class CheckAnnotationBuild {
    public static void main(String[] args) throws Exception {
        var mark = AnnotationBuildProbe.Mark.class;
        var expected = AnnotationBuildProbe.Sample.class.getRecordComponents()[0].getAnnotation(mark);
        var generated = Class.forName("Marked");
        var method = generated.getDeclaredMethod("run", long.class, int.class);
        if (!generated.getAnnotation(Deprecated.class).forRemoval()
                || !expected.equals(generated.getRecordComponents()[0].getAnnotation(mark))
                || !expected.equals(generated.getDeclaredField("x").getAnnotation(mark))
                || !expected.equals(method.getAnnotation(mark))
                || method.getParameters()[0].getAnnotation(mark) != null
                || !expected.equals(method.getParameters()[1].getAnnotation(mark)))
            throw new AssertionError();
        var components = generated.getRecordComponents();
        var names = (java.lang.reflect.AnnotatedParameterizedType) components[1].getAnnotatedType();
        if (!components[0].getAnnotatedType().isAnnotationPresent(AnnotationBuildProbe.Use.class)
                || !names.getAnnotatedActualTypeArguments()[0].isAnnotationPresent(AnnotationBuildProbe.Use.class))
            throw new AssertionError();
        var typed = Class.forName("Typed");
        var test = typed.getMethod("test", Object.class);
        if (test.getAnnotatedExceptionTypes()[0].getAnnotations().length != 1
                || test.getAnnotatedReceiverType().getAnnotations().length != 1
                || test.getAnnotatedParameterTypes()[0].getAnnotations().length != 1
                || test.getAnnotatedReturnType().getAnnotations().length != 1
                || typed.getTypeParameters()[0].getAnnotatedBounds()[0].getAnnotations().length != 1)
            throw new AssertionError();
        var numbers = Class.forName("Defaults").getMethod("numbers");
        if (!Arrays.equals((int[]) numbers.getDefaultValue(), new int[]{9, -17}))
            throw new AssertionError();
    }
}
