import javax.xml.transform.TransformerFactory;
import javax.xml.validation.SchemaFactory;

public class JaxpDefaultFactoryProbe extends JaxpFactorySelectionProbe {
    @Override SchemaFactory schema(String mode) {
        return mode.endsWith("default") ? SchemaFactory.newDefaultInstance() : super.schema(mode);
    }

    @Override TransformerFactory transform(String mode) {
        return mode.endsWith("default") ? TransformerFactory.newDefaultInstance() : super.transform(mode);
    }

    public static void main(String[] args) {
        new JaxpDefaultFactoryProbe().run(args[0]);
    }
}
