"use client";

import { Suspense, useEffect, useState } from "react";
import { useSearchParams, useRouter } from "next/navigation";
import { exchangeSessionToken, apiClient } from "@/lib/api";

function AuthContent() {
  const searchParams = useSearchParams();
  const router = useRouter();
  const [status, setStatus] = useState<"loading" | "error">("loading");
  const [errorMessage, setErrorMessage] = useState("");

  useEffect(() => {
    const token = searchParams.get("id_token") || searchParams.get("token");
    const shop = searchParams.get("shop");
    const host = searchParams.get("host");

    if (!token || !shop || !host) {
      setStatus("error");
      setErrorMessage("Missing authentication parameters. Please launch from Shopify Admin.");
      return;
    }

    async function doExchange() {
      try {
        const result = await exchangeSessionToken(shop!, host!, token!);
        apiClient.setToken(result.session_token);

        if (typeof window !== "undefined") {
          localStorage.setItem("operator", JSON.stringify(result.operator));
          localStorage.setItem("shop_domain", shop!);
        }

        router.replace("/dashboard");
      } catch (err) {
        setStatus("error");
        setErrorMessage(
          err instanceof Error ? err.message : "Authentication failed"
        );
      }
    }

    doExchange();
  }, [searchParams, router]);

  if (status === "error") {
    return (
      <div className="min-h-screen flex items-center justify-center bg-gray-950">
        <div className="bg-gray-900 border border-red-500/30 rounded-2xl p-8 max-w-md text-center">
          <div className="text-red-400 text-5xl mb-4">⚠</div>
          <h1 className="text-xl font-semibold text-white mb-2">Authentication Failed</h1>
          <p className="text-gray-400">{errorMessage}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen flex items-center justify-center bg-gray-950">
      <div className="text-center">
        <div className="animate-spin rounded-full h-12 w-12 border-t-2 border-b-2 border-indigo-500 mx-auto mb-4" />
        <p className="text-gray-400">Authenticating...</p>
      </div>
    </div>
  );
}

export default function AuthPage() {
  return (
    <Suspense
      fallback={
        <div className="min-h-screen flex items-center justify-center bg-gray-950">
          <div className="animate-spin rounded-full h-12 w-12 border-t-2 border-b-2 border-indigo-500 mx-auto" />
        </div>
      }
    >
      <AuthContent />
    </Suspense>
  );
}
