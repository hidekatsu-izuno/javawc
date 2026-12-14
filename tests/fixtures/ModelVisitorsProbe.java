import java.lang.annotation.Annotation;
import java.util.*;
import javax.lang.model.element.*;
import javax.lang.model.type.*;
import javax.lang.model.util.*;

public class ModelVisitorsProbe {
    static final class NumberValue implements AnnotationValue {
        public Object getValue() { return 42; }
        public String toString() { return "42"; }
        public <R,P> R accept(AnnotationValueVisitor<R,P> visitor, P arg) {
            return visitor.visitInt(42, arg);
        }
    }
    static final class Values extends SimpleAnnotationValueVisitor8<String,String> {
        Values() { super("fallback"); }
        protected String defaultAction(Object value, String arg) {
            return value.getClass().getSimpleName() + "-" + value + "-" + arg;
        }
    }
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
    static final class Elements extends SimpleElementVisitor8<String, String> {
        Elements() { super("default element"); }
        String defaultValue() { return DEFAULT_VALUE; }
    }
    static final class Types extends SimpleTypeVisitor8<String, String> {
        Types() { super("default type"); }
    }
    public static void main(String[] args) {
        Values v = new Values();
        AnnotationValue annotation = new NumberValue();
        System.out.println(v.visit(annotation));
        System.out.println(v.visit(annotation, "explicit"));
        System.out.println(v.visitString("source", "text"));
        System.out.println(v.visitBoolean(true, "flag"));
        try {
            v.visitUnknown(annotation, "arg");
        } catch (UnknownAnnotationValueException ex) {
            System.out.println(ex.getUnknownAnnotationValue() == annotation);
            System.out.println(ex.getArgument());
            System.out.println(ex.getMessage());
        }
        Types types = new Types();
        System.out.println(types.visitArray(null, "array"));
        System.out.println(types.visitUnion(null, "union"));
        System.out.println(types.visitIntersection(null, "intersection"));
        Variable field = new Variable(ElementKind.FIELD);
        Variable constant = new Variable(ElementKind.ENUM_CONSTANT);
        Variable local = new Variable(ElementKind.LOCAL_VARIABLE);
        Elements elements = new Elements();
        System.out.println(elements.defaultValue());
        System.out.println(elements.visit(field, "field"));
        System.out.println(elements.visit(local));
        List<Element> inputs = Arrays.<Element>asList(field, local, constant, field);
        List<VariableElement> fields = ElementFilter.fieldsIn(inputs);
        System.out.println(fields.size());
        System.out.println(fields.get(1) == constant);
        System.out.println(ElementFilter.fieldsIn(new LinkedHashSet<Element>(inputs)).size());
        System.out.println(ElementFilter.methodsIn(inputs).size());
    }
}
