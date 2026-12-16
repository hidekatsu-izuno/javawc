package app;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public class ReflectDefaultDispatchProbe {
    static void invoke(Class<?> owner, Object receiver) throws Exception {
        Method method = owner.getMethod("f", int.class);
        System.out.println(receiver.getClass().getName() + " via " + method.getDeclaringClass().getName());
        try {
            System.out.println(method.invoke(receiver, 3));
        } catch (InvocationTargetException e) {
            System.out.println(e.getCause());
            for (StackTraceElement frame : e.getCause().getStackTrace()) System.out.println(frame);
            for (StackTraceElement frame : e.getStackTrace()) System.out.println(frame);
        } catch (LinkageError error) {
            System.out.println("direct " + error);
        }
    }

    public static void main(String[] args) throws Exception {
        invoke(A.class, new Diamond());
        invoke(A.class, new Back());
        invoke(Indirect.class, new Indirect());
        invoke(Re.class, new ReImpl());
        invoke(A.class, new ReImpl());
        invoke(Foo.class, new Bar());
        invoke(A.class, new ProtectedChild());
        invoke(A.class, new PackageChild());
        invoke(A.class, new PrivateChild());
        invoke(A.class, new StaticChild());
        invoke(Required.class, new MissingChild());
        invoke(Required.class, new RestrictedChild());
        invoke(A.class, new Restored());
    }
}
