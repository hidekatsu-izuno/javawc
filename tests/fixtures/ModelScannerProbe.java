import java.lang.annotation.Annotation;
import java.util.*;
import javax.lang.model.element.*;
import javax.lang.model.type.*;
import javax.lang.model.util.*;

public class ModelScannerProbe {
    static final class Variable implements VariableElement {
        final ElementKind kind;
        Variable(ElementKind kind) { this.kind = kind; }
        public Name getSimpleName() { return null; }
        public Object getConstantValue() { return null; }
        public TypeMirror asType() { return null; }
        public ElementKind getKind() { return kind; }
        public Set<Modifier> getModifiers() { return Collections.emptySet(); }
        public Element getEnclosingElement() { return null; }
        public List<? extends Element> getEnclosedElements() { return Collections.emptyList(); }
        public List<? extends AnnotationMirror> getAnnotationMirrors() { return Collections.emptyList(); }
        public <A extends Annotation> A getAnnotation(Class<A> type) { return null; }
        public <A extends Annotation> A[] getAnnotationsByType(Class<A> type) { return null; }
        public <R,P> R accept(ElementVisitor<R,P> visitor, P arg) { return visitor.visitVariable(this, arg); }
    }

    static final class Primitive implements PrimitiveType {
        final TypeKind kind;
        Primitive(TypeKind kind) { this.kind = kind; }
        public TypeKind getKind() { return kind; }
        public List<? extends AnnotationMirror> getAnnotationMirrors() { return Collections.emptyList(); }
        public <A extends Annotation> A getAnnotation(Class<A> type) { return null; }
        public <A extends Annotation> A[] getAnnotationsByType(Class<A> type) { return null; }
        public <R,P> R accept(TypeVisitor<R,P> visitor, P arg) { return visitor.visitPrimitive(this, arg); }
    }

    static final class Kinds extends ElementKindVisitor8<String,String> {
        Kinds() { super("variable"); }
        public String visitVariableAsField(VariableElement element, String arg) { return "field-" + arg; }
    }
    static final class Primitives extends TypeKindVisitor8<String,String> {
        Primitives() { super("primitive"); }
        public String visitPrimitiveAsLong(PrimitiveType type, String arg) { return "long-" + arg; }
    }
    static final class Scanner extends ElementScanner8<String,String> {
        int count;
        Scanner() { super("empty"); }
        public String visitVariable(VariableElement element, String arg) {
            count++;
            if (element.getKind() == ElementKind.FIELD) return super.visitVariable(element, arg);
            return element.getKind().name() + "-" + arg;
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ElementScanner8.class.getTypeParameters().length);
        System.out.println(ElementScanner6.class.getDeclaredField("DEFAULT_VALUE").getGenericType().getTypeName());
        System.out.println(ElementFilter.class.getMethod("fieldsIn", Iterable.class).getGenericReturnType().getTypeName());
        Variable field = new Variable(ElementKind.FIELD);
        Variable local = new Variable(ElementKind.LOCAL_VARIABLE);
        Variable resource = new Variable(ElementKind.RESOURCE_VARIABLE);
        Kinds kinds = new Kinds();
        System.out.println(kinds.visit(field, "test"));
        System.out.println(kinds.visit(local));
        System.out.println(kinds.visit(resource));
        Scanner scanner = new Scanner();
        System.out.println(scanner.scan(field));
        System.out.println(scanner.scan(Arrays.asList(field, local, resource), "scan"));
        System.out.println(scanner.count);
        System.out.println(scanner.scan(Collections.<Element>emptyList(), "empty"));
        Primitives primitive = new Primitives();
        System.out.println(primitive.visit(new Primitive(TypeKind.INT)));
        System.out.println(primitive.visit(new Primitive(TypeKind.LONG), "value"));
    }
}
