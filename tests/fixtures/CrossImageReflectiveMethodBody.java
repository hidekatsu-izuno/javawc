package reflectmethod;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Executable;
import java.lang.reflect.Member;
import java.lang.reflect.AnnotatedElement;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Parameter;
import java.lang.reflect.TypeVariable;
import java.util.List;

public final class CrossImageReflectiveMethodBody {
    public static Object execute(Method method, Object receiver, Object[] arguments) throws Exception {
        try {
            return method.invoke(receiver, arguments);
        } catch (InvocationTargetException error) {
            return "thrown:" + error.getCause().getMessage();
        } catch (IllegalAccessException error) {
            return "denied";
        } catch (IllegalArgumentException error) {
            return "argument";
        } catch (NullPointerException error) {
            return "receiver";
        }
    }

    public static Method find() throws Exception {
        return CrossImageReflectiveMethodProbe.Target.class.getMethod("stat", long.class);
    }

    public static String describe(Method method) throws Exception {
        Member member = method;
        Executable executable = method;
        Class<?>[] parameters = executable.getParameterTypes();
        boolean primitive = parameters[0] == long.class;
        parameters[0] = void.class;
        Object erased = method;
        return member.getName() + ":" + (method.getDeclaringClass() == CrossImageReflectiveMethodProbe.Target.class)
                + ":" + (method.getReturnType() == long.class) + ":" + primitive
                + ":" + (method.getParameterTypes()[0] == long.class)
                + ":" + executable.getParameterCount() + ":" + member.getModifiers()
                + ":" + executable.getParameters()[0].getName() + ":" + method.getExceptionTypes()[0].getName()
                + ":" + method.isBridge() + ":" + method.isSynthetic() + ":" + method.isVarArgs()
                + ":" + erased.hashCode() + ":" + erased.equals(find()) + ":" + method.toString();
    }

    public static String describeGeneric(Method method, Method element) {
        AnnotatedElement declaration = method;
        Executable executable = method;
        TypeVariable<?> variable = executable.getTypeParameters()[0];
        CrossImageReflectiveMethodProbe.Note[] notes =
                declaration.getDeclaredAnnotationsByType(CrossImageReflectiveMethodProbe.Note.class);
        CrossImageReflectiveMethodProbe.Notes container =
                declaration.getAnnotation(CrossImageReflectiveMethodProbe.Notes.class);
        AnnotatedParameterizedType result = (AnnotatedParameterizedType) method.getAnnotatedReturnType();
        AnnotatedType argument = result.getAnnotatedActualTypeArguments()[0];
        CrossImageReflectiveMethodProbe.TypeMark[] marks =
                argument.getAnnotationsByType(CrossImageReflectiveMethodProbe.TypeMark.class);
        return "generic:" + method.toGenericString()
                + "\ntypes:" + method.getGenericReturnType().getTypeName()
                + ":" + executable.getGenericParameterTypes()[0].getTypeName()
                + ":" + executable.getGenericExceptionTypes()[0].getTypeName()
                + ":" + variable.getName() + ":" + variable.getGenericDeclaration().equals(method)
                + ":" + variable.getBounds()[1].getTypeName()
                + ":" + variable.getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + variable.getAnnotatedBounds()[0].getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + "\nannotations:" + declaration.getDeclaredAnnotations().length + ":" + notes[0].value()
                + ":" + notes[1].value() + ":" + container.value()[1].value()
                + ":" + declaration.getAnnotationsByType(CrossImageReflectiveMethodProbe.Note.class).length
                + ":" + declaration.isAnnotationPresent(CrossImageReflectiveMethodProbe.Notes.class)
                + ":" + ((CrossImageReflectiveMethodProbe.Note) executable.getParameterAnnotations()[0][0]).value()
                + ":" + result.getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + executable.getAnnotatedParameterTypes()[0].getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + executable.getAnnotatedExceptionTypes()[0].getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + element.getDefaultValue()
                + ":" + marks[0].value() + ":" + marks[1].value();
    }

    public static Parameter lookupParameter() throws Exception {
        return CrossImageReflectiveMethodProbe.class
                .getMethod("pack", int.class, List[].class).getParameters()[1];
    }

    public static String describeParameters(Parameter parameter, Parameter constructor) throws Exception {
        Parameter sameParameter = lookupParameter();
        Parameter sameConstructor = CrossImageReflectiveMethodProbe.Packet.class
                .getConstructor(List.class).getParameters()[0];
        Parameter otherConstructor = CrossImageReflectiveMethodProbe.Packet.class
                .getConstructor(String.class).getParameters()[0];
        AnnotatedArrayType array = (AnnotatedArrayType) parameter.getAnnotatedType();
        AnnotatedParameterizedType component = (AnnotatedParameterizedType) array.getAnnotatedGenericComponentType();
        AnnotatedParameterizedType ctorType = (AnnotatedParameterizedType) constructor.getAnnotatedType();
        AnnotatedElement erased = parameter;
        CrossImageReflectiveMethodProbe.Note[] notes =
                erased.getDeclaredAnnotationsByType(CrossImageReflectiveMethodProbe.Note.class);
        CrossImageReflectiveMethodProbe.Notes container =
                erased.getAnnotation(CrossImageReflectiveMethodProbe.Notes.class);
        CrossImageReflectiveMethodProbe.Note[] ctorNotes =
                constructor.getAnnotationsByType(CrossImageReflectiveMethodProbe.Note.class);
        notes[0] = null;
        erased.getDeclaredAnnotations()[0] = null;
        return "parameter:" + parameter.getParameterizedType().getTypeName()
                + ":" + parameter + ":" + parameter.isVarArgs() + ":" + parameter.isNamePresent()
                + ":" + parameter.equals(sameParameter) + ":" + sameParameter.equals(parameter)
                + ":" + (parameter.hashCode() == sameParameter.hashCode()) + ":" + parameter.equals(null)
                + ":" + (parameter.getDeclaringExecutable().getParameters()[0].equals(parameter))
                + ":" + component.getAnnotatedActualTypeArguments()[0].getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + erased.getAnnotationsByType(CrossImageReflectiveMethodProbe.Note.class)[0].value()
                + ":" + notes[1].value() + ":" + container.value()[0].value()
                + ":" + erased.isAnnotationPresent(CrossImageReflectiveMethodProbe.Notes.class)
                + "\nconstructor-parameter:" + constructor.getParameterizedType().getTypeName()
                + ":" + constructor.equals(sameConstructor) + ":" + sameConstructor.equals(constructor)
                + ":" + constructor.equals(otherConstructor)
                + ":" + ctorType.getAnnotatedActualTypeArguments()[0].getAnnotation(CrossImageReflectiveMethodProbe.TypeMark.class).value()
                + ":" + ctorNotes[0].value() + ":" + ctorNotes[1].value();
    }
}
