import javax.xml.parsers.FactoryConfigurationError;
import javax.xml.transform.TransformerFactoryConfigurationError;

public class XmlFactoryErrorsProbe {
    static class ProviderException extends Exception {
        int calls;
        public String getMessage() {
            return "provider " + ++calls;
        }
    }

    public static void main(String[] args) {
        ProviderException provider = new ProviderException();
        FactoryConfigurationError parser = new FactoryConfigurationError(provider, null);
        TransformerFactoryConfigurationError transformer =
                new TransformerFactoryConfigurationError(provider, null);
        System.out.println(parser.getMessage());
        System.out.println(transformer.getMessage());
        System.out.println(parser.getMessage());
        System.out.println(new FactoryConfigurationError(provider, "").getMessage());
        System.out.println(new TransformerFactoryConfigurationError(null, null).getMessage());
        System.out.println(new FactoryConfigurationError(new Exception("missing")).getMessage());
        System.out.println(new javax.xml.stream.FactoryConfigurationError((Exception) null).getMessage());
        try {
            new FactoryConfigurationError((Exception) null);
        } catch (NullPointerException expected) {
            System.out.println("null parser cause");
        }
        try {
            new TransformerFactoryConfigurationError((Exception) null);
        } catch (NullPointerException expected) {
            System.out.println("null transformer cause");
        }
    }
}
