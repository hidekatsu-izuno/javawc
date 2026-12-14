import java.lang.annotation.Annotation;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import javax.lang.model.element.AnnotationMirror;
import javax.lang.model.type.*;

public class MirroredTypesProbe {
    static final class Mirror implements TypeMirror {
        final String name;
        Mirror(String name) { this.name = name; }
        public String toString() { return name; }
        public TypeKind getKind() { return TypeKind.OTHER; }
        public List<? extends AnnotationMirror> getAnnotationMirrors() { return Collections.emptyList(); }
        public <A extends Annotation> A getAnnotation(Class<A> type) { return null; }
        public <A extends Annotation> A[] getAnnotationsByType(Class<A> type) { return null; }
        public <R,P> R accept(TypeVisitor<R,P> visitor, P arg) { return visitor.visitUnknown(this, arg); }
    }

    static void inspect(MirroredTypesException exception, TypeMirror first) {
        List<? extends TypeMirror> mirrors = exception.getTypeMirrors();
        System.out.println(exception.getMessage());
        System.out.println(mirrors == exception.getTypeMirrors());
        System.out.println(mirrors.size());
        System.out.println(mirrors.get(0) == first);
        try {
            mirrors.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("read only");
        }
    }

    public static void main(String[] args) throws Exception {
        Mirror first = new Mirror("example.A");
        Mirror second = new Mirror("example.B");
        try {
            throw new MirroredTypeException(first);
        } catch (MirroredTypesException exception) {
            System.out.println(((MirroredTypeException) exception).getTypeMirror() == first);
            inspect(exception, first);
        }
        List<TypeMirror> source = new ArrayList<>();
        source.add(first);
        source.add(second);
        source.add(first);
        source.add(null);
        MirroredTypesException multiple = new MirroredTypesException(source);
        source.clear();
        inspect(multiple, first);
        System.out.println(new MirroredTypesException(source).getMessage());
        try {
            new MirroredTypeException(null);
        } catch (NullPointerException expected) {
            System.out.println("null mirror");
        }
        try {
            new MirroredTypesException(null);
        } catch (NullPointerException expected) {
            System.out.println("null list");
        }
        System.out.println(TypeMirror.class.getMethod("accept", TypeVisitor.class, Object.class)
                .getGenericParameterTypes()[0].getTypeName());
        System.out.println(TypeMirror.class.getMethod("getAnnotationMirrors").getDeclaringClass().getName());
        System.out.println(javax.lang.model.element.Element.class.getMethod("getAnnotationsByType", Class.class)
                .getDeclaringClass().getName());
        System.out.println(MirroredTypesException.class.getMethod("getTypeMirrors")
                .getGenericReturnType().getTypeName());
        System.out.println(MirroredTypesException.class.getConstructor(List.class)
                .getGenericParameterTypes()[0].getTypeName());
    }
}
