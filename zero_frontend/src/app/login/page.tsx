"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";

export default function LoginPage() {
  const router = useRouter();

  useEffect(() => {
    const token = typeof window !== "undefined" ? localStorage.getItem("session_token") : null;
    if (token) {
      router.replace("/dashboard");
    }
  }, [router]);

  return (
    <div className="min-h-screen flex items-center justify-center bg-gray-950">
      <div className="bg-gray-900 border border-gray-800 rounded-2xl p-10 max-w-md text-center shadow-2xl">
        <div className="text-5xl mb-6">🔒</div>
        <h1 className="text-2xl font-bold text-white mb-3">Zero Chat Dashboard</h1>
        <p className="text-gray-400 mb-6">
          To access the dashboard, please open the <strong className="text-indigo-400">Zero Chat</strong> app
          from your Shopify Admin and click <strong className="text-indigo-400">&ldquo;Open Dashboard&rdquo;</strong>.
        </p>
        <div className="bg-gray-800/50 rounded-xl p-4 text-sm text-gray-500">
          <p>The dashboard requires authentication through your Shopify store.</p>
        </div>
      </div>
    </div>
  );
}
