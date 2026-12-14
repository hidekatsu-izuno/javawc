import java.io.Writer;
import java.util.List;
import java.util.Map;
import javax.lang.model.element.*;
import javax.lang.model.util.Elements;
import javax.lang.model.util.Types;

public class ModelUtilitiesProbe implements Elements {
    public PackageElement getPackageElement(CharSequence name) {
        System.out.println("package " + name);
        return null;
    }
    public TypeElement getTypeElement(CharSequence name) {
        System.out.println("type " + name);
        return null;
    }
    public Map<? extends ExecutableElement, ? extends AnnotationValue>
            getElementValuesWithDefaults(AnnotationMirror a) { return null; }
    public String getDocComment(Element e) { return null; }
    public boolean isDeprecated(Element e) { return false; }
    public Name getBinaryName(TypeElement t) { return null; }
    public PackageElement getPackageOf(Element e) { return null; }
    public List<? extends Element> getAllMembers(TypeElement t) { return null; }
    public List<? extends AnnotationMirror> getAllAnnotationMirrors(Element e) { return null; }
    public boolean hides(Element hider, Element hidden) { return false; }
    public boolean overrides(ExecutableElement a, ExecutableElement b, TypeElement t) { return false; }
    public String getConstantExpression(Object value) { return null; }
    public void printElements(Writer w, Element... elements) {}
    public Name getName(CharSequence name) { return null; }
    public boolean isFunctionalInterface(TypeElement t) { return false; }

    public static void main(String[] args) throws Exception {
        Elements elements = new ModelUtilitiesProbe();
        System.out.println(elements.getAllModuleElements().size());
        System.out.println(elements.getAllPackageElements("app").isEmpty());
        System.out.println(elements.getAllTypeElements("app.Main").isEmpty());
        System.out.println(elements.getModuleElement("app") == null);
        System.out.println(elements.getModuleOf(null) == null);
        System.out.println(elements.isBridge(null));
        System.out.println(elements.getOrigin(null).name());
        for (Elements.Origin origin : Elements.Origin.values()) {
            System.out.println(origin.name() + ":" + origin.isDeclared());
        }
        System.out.println(Types.class.isInterface());
        System.out.println(Types.class.getMethod("getDeclaredType",
                TypeElement.class, javax.lang.model.type.TypeMirror[].class).isVarArgs());
    }
}
