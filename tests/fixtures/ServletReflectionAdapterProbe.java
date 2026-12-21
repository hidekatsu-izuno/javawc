import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedTypeVariable;
import java.lang.reflect.AnnotatedWildcardType;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.TypeVariable;
import java.util.List;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/adapters")
public final class ServletReflectionAdapterProbe extends HttpServlet {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    public @interface Mark {}

    public static class Box<T extends Number> {
        public List<? extends @Mark T[]> items;
        public String name;
        public @Mark String label;
        public long convert(int n, String s) { return n; }
        public @Mark String marked(@Mark String s) { return s; }
    }

    private static void checkErased() throws ReflectiveOperationException {
        for (String field : new String[]{"name", "label"}) {
            var f = Box.class.getField(field);
            if (f.getGenericType() != f.getType() || f.getAnnotatedType().getType() != String.class
                    || f.getAnnotatedType().isAnnotationPresent(Mark.class) != field.equals("label"))
                throw new AssertionError(f);
        }
        var method = Box.class.getMethod("convert", int.class, String.class);
        var types = method.getGenericParameterTypes();
        var annotated = method.getAnnotatedParameterTypes();
        if (types.getClass() != Class[].class || types[0] != int.class || types[1] != String.class
                || annotated[0].getType() != int.class || annotated[1].getType() != String.class
                || method.getReturnType() != method.getGenericReturnType()
                || method.getAnnotatedReturnType().getType() != long.class)
            throw new AssertionError(method);
        types[0] = null;
        annotated[1] = null;
        if (method.getGenericParameterTypes()[0] != int.class
                || method.getAnnotatedParameterTypes()[1].getType() != String.class
                || method.getParameters()[1].getParameterizedType() != String.class
                || method.getParameters()[0].getAnnotatedType().getType() != int.class)
            throw new AssertionError(method);
        var marked = Box.class.getMethod("marked", String.class);
        if (!marked.getAnnotatedReturnType().isAnnotationPresent(Mark.class)
                || !marked.getAnnotatedParameterTypes()[0].isAnnotationPresent(Mark.class)
                || !marked.getParameters()[0].getAnnotatedType().isAnnotationPresent(Mark.class))
            throw new AssertionError(marked);
    }

    private static String genericMetadata() throws ReflectiveOperationException {
        checkErased();
        var field = Box.class.getField("items");
        var list = (AnnotatedParameterizedType) field.getAnnotatedType();
        var args = list.getAnnotatedActualTypeArguments();
        var wildcard = (AnnotatedWildcardType) args[0];
        args[0] = null;
        if (list.getAnnotatedActualTypeArguments()[0] == null) throw new AssertionError();
        var array = (AnnotatedArrayType) wildcard.getAnnotatedUpperBounds()[0];
        var component = (AnnotatedTypeVariable) array.getAnnotatedGenericComponentType();
        var variable = (TypeVariable<?>) component.getType();
        return variable.getName() + "/" + (variable.getGenericDeclaration() == Box.class)
                + "/" + component.isAnnotationPresent(Mark.class)
                + "/" + component.getAnnotatedBounds()[0].getType().getTypeName();
    }

    public static int twice(int n) {
        return n * 2;
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        try {
            Method parse = Integer.class.getMethod("parseInt", String.class);
            Method substring = String.class.getMethod("substring", int.class);
            Method local = ServletReflectionAdapterProbe.class.getMethod("twice", int.class);
            Object n = parse.invoke(null, "2");
            String text = substring.invoke("abcd", n) + "/" + local.invoke(null, n);
            try {
                parse.invoke(null, "bad");
                throw new AssertionError();
            } catch (InvocationTargetException expected) {
                text += "/" + expected.getCause().getClass().getSimpleName();
            }
            try {
                substring.invoke(null, 1);
                throw new AssertionError();
            } catch (NullPointerException expected) {
                text += "/null";
            }
            try {
                substring.invoke("abcd", "1");
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                text += "/argument";
            }
            response.getWriter().write(text + "/" + parse.invoke(null, "7") + "/" + genericMetadata());
        } catch (ReflectiveOperationException failure) {
            throw new IOException(failure);
        }
    }
}
